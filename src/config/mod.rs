//! Configuration management for the Omni CLI.

mod persona;

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::agent::{AgentMode, LlmProvider};
use agent_core::registry::{self, ProviderRegistry, resolve_api_key};
use synapse_client::SynapseClient;

pub use agent_core::permission::{AgentPermissions, PermissionPreset};
pub use agent_core::registry::{ModelInfo, ProviderApiType, ProviderConfig};
pub use persona::{
    KnowledgeChunk, KnowledgeConfig, KnowledgePack, KnowledgePackRef, KnowledgePriority,
    PackEmbeddings, Persona, list_personas, load_persona, personas_dir,
};

/// Individual agent definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentDefinition {
    /// Description shown in agent switcher.
    #[serde(default)]
    pub description: String,

    /// Model override (uses default if not set).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,

    /// Permission defaults for this agent.
    #[serde(default)]
    pub permissions: AgentPermissions,
}

/// Application configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// API configuration.
    pub api: ApiConfig,

    /// TUI configuration.
    pub tui: TuiConfig,

    /// Agent configuration.
    pub agent: AgentConfig,

    /// Authentication configuration.
    pub auth: AuthConfig,
}

/// Legacy authentication state.
///
/// Earlier `omni auth login` stored an account session token here, which the
/// Synapse gateway never accepted (it takes only `synapse_` API keys). It is
/// still read so old config files parse, but never written back; `omni auth
/// login` now stores a Synapse API key on the `synapse` provider instead
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AuthConfig {
    /// Legacy session token (ignored, dropped on the next save)
    #[serde(skip_serializing)]
    pub access_token: Option<String>,
}

/// Prefix every Synapse API key carries
pub const SYNAPSE_KEY_PREFIX: &str = "synapse_";

/// Default hosted Synapse gateway (mirrors the agent-core provider default)
pub const DEFAULT_SYNAPSE_GATEWAY_URL: &str = "https://gateway.synapse.omni.dev";

/// Gateway the Synapse client falls back to when the provider sets no base URL
const LOCAL_SYNAPSE_GATEWAY_URL: &str = "http://localhost:6000";

/// Embedding and condensing models when calling `OpenAI` directly
const OPENAI_EMBEDDING_MODEL: &str = "text-embedding-3-small";
const OPENAI_CONDENSE_MODEL: &str = "gpt-4o-mini";

/// The same models through the Synapse gateway, which routes provider-prefixed ids
const SYNAPSE_EMBEDDING_MODEL: &str = "openai/text-embedding-3-small";
const SYNAPSE_CONDENSE_MODEL: &str = "openai/gpt-4o-mini";

/// Base URL the Synapse client talks to for a provider config
fn synapse_base_url(config: &ProviderConfig) -> &str {
    config
        .base_url
        .as_deref()
        .unwrap_or(LOCAL_SYNAPSE_GATEWAY_URL)
}

/// Where retrieval AI (knowledge embeddings and query condensing) is sent
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetrievalRoute {
    /// Key sent as the bearer token
    pub api_key: String,
    /// OpenAI-compatible API root, including `/v1`
    pub base_url: String,
    /// Embedding model id
    pub embedding_model: String,
    /// Chat model id used to condense retrieval queries
    pub condense_model: String,
}

/// Validate the shape of a pasted Synapse API key, returning it trimmed.
///
/// # Errors
///
/// Returns an error if the key is empty, lacks the `synapse_` prefix, or
/// contains whitespace.
pub fn normalize_synapse_key(input: &str) -> anyhow::Result<String> {
    let key = input.trim();
    if key.is_empty() {
        anyhow::bail!("no Synapse API key entered");
    }
    if !key.starts_with(SYNAPSE_KEY_PREFIX) || key.len() == SYNAPSE_KEY_PREFIX.len() {
        anyhow::bail!("Synapse API keys start with `{SYNAPSE_KEY_PREFIX}`");
    }
    if key.chars().any(char::is_whitespace) {
        anyhow::bail!("a Synapse API key cannot contain whitespace");
    }
    Ok(key.to_string())
}

impl Config {
    /// Load configuration from the default path.
    ///
    /// Loads global config first, then merges project-local config if present.
    ///
    /// # Errors
    ///
    /// Returns an error if the configuration file cannot be read or parsed.
    pub fn load() -> anyhow::Result<Self> {
        // Load global config
        let global_path = Self::config_path()?;
        let mut config = if global_path.exists() {
            let contents = std::fs::read_to_string(&global_path)?;
            toml::from_str(&contents)?
        } else {
            Self::default()
        };

        // Merge project-local config if it exists
        if let Ok(project_path) = Self::project_config_path() {
            if project_path.exists() {
                let contents = std::fs::read_to_string(&project_path)?;
                let project_config: Self = toml::from_str(&contents)?;
                config.merge(project_config);
            }
        }

        Ok(config)
    }

    /// Get the project-local configuration file path.
    ///
    /// Looks for `.omni/config.toml` in the current directory.
    pub fn project_config_path() -> anyhow::Result<PathBuf> {
        let cwd = std::env::current_dir()?;
        Ok(cwd.join(".omni").join("config.toml"))
    }

    /// Merge another config into this one (project overrides global).
    fn merge(&mut self, other: Self) {
        // Agent model override
        if other.agent.model != AgentConfig::default().model {
            self.agent.model = other.agent.model;
        }
        if other.agent.max_tokens != AgentConfig::default().max_tokens {
            self.agent.max_tokens = other.agent.max_tokens;
        }

        // API config overrides
        if other.api.port != ApiConfig::default().port {
            self.api.port = other.api.port;
        }
        if other.api.host != ApiConfig::default().host {
            self.api.host = other.api.host;
        }
    }

    /// Get the configuration file path.
    ///
    /// # Errors
    ///
    /// Returns an error if the config directory cannot be determined.
    pub fn config_path() -> anyhow::Result<PathBuf> {
        Ok(Self::config_dir()?.join("config.toml"))
    }

    /// Get the config directory path (`~/.config/omni/cli/`).
    ///
    /// # Errors
    ///
    /// Returns an error if the config directory cannot be determined.
    pub fn config_dir() -> anyhow::Result<PathBuf> {
        let base = directories::BaseDirs::new()
            .ok_or_else(|| anyhow::anyhow!("could not determine config directory"))?;

        Ok(base.config_dir().join("omni").join("cli"))
    }

    /// Get the data directory path (`~/.local/share/omni/cli/`).
    ///
    /// # Errors
    ///
    /// Returns an error if the data directory cannot be determined.
    pub fn data_dir() -> anyhow::Result<PathBuf> {
        let base = directories::BaseDirs::new()
            .ok_or_else(|| anyhow::anyhow!("could not determine data directory"))?;

        Ok(base.data_dir().join("omni").join("cli"))
    }

    /// Get the conversation history file path.
    ///
    /// # Errors
    ///
    /// Returns an error if the data directory cannot be determined.
    pub fn history_path() -> anyhow::Result<PathBuf> {
        Ok(Self::data_dir()?.join("conversation.json"))
    }

    /// Get the state file path for persisting runtime state
    fn state_path() -> anyhow::Result<PathBuf> {
        Ok(Self::data_dir()?.join("state.json"))
    }

    /// Save the current agent mode
    ///
    /// # Errors
    ///
    /// Returns an error if the state file cannot be written.
    pub fn save_mode(mode: AgentMode) -> anyhow::Result<()> {
        let path = Self::state_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mode_str = match mode {
            AgentMode::Build => "build",
            AgentMode::Plan => "plan",
        };

        let state = serde_json::json!({ "mode": mode_str });
        std::fs::write(&path, serde_json::to_string_pretty(&state)?)?;
        Ok(())
    }

    /// Load the saved agent mode
    ///
    /// Returns the default mode (Build) if no state file exists or parsing fails.
    #[must_use]
    pub fn load_mode() -> AgentMode {
        let Ok(path) = Self::state_path() else {
            return AgentMode::default();
        };

        let Ok(contents) = std::fs::read_to_string(&path) else {
            return AgentMode::default();
        };

        let Ok(state) = serde_json::from_str::<serde_json::Value>(&contents) else {
            return AgentMode::default();
        };

        match state.get("mode").and_then(|v| v.as_str()) {
            Some("plan") => AgentMode::Plan,
            _ => AgentMode::Build,
        }
    }

    /// Persist configuration to the global config file.
    ///
    /// # Errors
    ///
    /// Returns an error if serialization or file writing fails.
    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::config_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, toml::to_string_pretty(self)?)?;
        Ok(())
    }

    /// Load only the global config file (no project-local merge), for
    /// commands that write the global file back.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or parsed.
    pub fn load_global() -> anyhow::Result<Self> {
        let path = Self::config_path()?;
        if path.exists() {
            Ok(toml::from_str(&std::fs::read_to_string(&path)?)?)
        } else {
            Ok(Self::default())
        }
    }

    /// Base URL of the configured Synapse gateway
    #[must_use]
    pub fn synapse_gateway_url(&self) -> String {
        self.agent
            .providers
            .get("synapse")
            .and_then(|p| p.base_url.clone())
            .unwrap_or_else(|| DEFAULT_SYNAPSE_GATEWAY_URL.to_string())
    }

    /// Store a Synapse API key on the `synapse` provider and make Synapse the
    /// active provider, so every Synapse client path authenticates with it.
    ///
    /// Gateway model ids are provider-prefixed, so a bare model id (e.g.
    /// `claude-sonnet-5-5`) is prefixed with its provider.
    pub fn set_synapse_key(&mut self, key: String) {
        let synapse = self
            .agent
            .providers
            .entry("synapse".to_string())
            .or_insert_with(|| {
                registry::default_providers()
                    .remove("synapse")
                    .unwrap_or_default()
            });
        synapse.api_key = Some(key);

        if !self.agent.model.contains('/') {
            if let Some(provider) = self.agent.provider_for_model(&self.agent.model) {
                let provider = provider.to_string();
                if provider != "synapse" {
                    self.agent.model = format!("{provider}/{}", self.agent.model);
                }
            }
        }
        self.agent.provider = "synapse".to_string();
        self.auth.access_token = None;
    }

    /// Remove the stored Synapse API key. When Synapse was the active
    /// provider, fall back to the default provider and an unprefixed model
    pub fn clear_synapse_key(&mut self) {
        if let Some(synapse) = self.agent.providers.get_mut("synapse") {
            synapse.api_key = None;
        }
        if self.agent.provider == "synapse" {
            let fallback = AgentConfig::default().provider;
            if let Some(model) = self
                .agent
                .model
                .strip_prefix(&format!("{fallback}/"))
                .map(str::to_string)
            {
                self.agent.model = model;
            }
            self.agent.provider = fallback;
        }
        self.auth.access_token = None;
    }
}

/// API server configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiConfig {
    /// Host to bind to.
    pub host: String,

    /// Port to bind to.
    pub port: u16,

    /// API token for authentication (optional, but required for remote access).
    /// Can also be set via `OMNI_API_TOKEN` environment variable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 7890,
            token: None,
        }
    }
}

impl ApiConfig {
    /// Get the API token, preferring env var over config file.
    #[must_use]
    pub fn token(&self) -> Option<String> {
        std::env::var("OMNI_API_TOKEN")
            .ok()
            .or_else(|| self.token.clone())
    }

    /// Generate a new random API token.
    #[must_use]
    pub fn generate_token() -> String {
        use rand::RngExt;
        let mut rng = rand::rng();
        let bytes: [u8; 32] = rng.random();
        format!("omni_{}", hex::encode(bytes))
    }
}

/// TUI configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TuiConfig {
    /// Enable mouse support.
    pub mouse: bool,

    /// Show ecosystem tips on welcome screen.
    pub tips: bool,
}

impl Default for TuiConfig {
    fn default() -> Self {
        Self {
            mouse: true,
            tips: true,
        }
    }
}

/// Agent configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentConfig {
    /// Active provider name (key in providers table).
    pub provider: String,

    /// Model to use.
    pub model: String,

    /// Maximum tokens in response.
    pub max_tokens: u32,

    /// Persona name to use (default: "orin").
    pub persona: String,

    /// Default agent to use on startup.
    pub default_agent: String,

    /// Manifold registry URL for knowledge pack resolution.
    #[serde(default = "AgentConfig::default_manifold_url")]
    pub manifold_url: String,

    /// Provider definitions. Entries in a config file add to or replace the
    /// built-in providers rather than hiding them.
    #[serde(
        default = "AgentConfig::default_providers",
        deserialize_with = "deserialize_providers"
    )]
    pub providers: HashMap<String, ProviderConfig>,

    /// Agent definitions.
    #[serde(default = "AgentConfig::default_agents")]
    pub agents: HashMap<String, AgentDefinition>,

    /// Known models with provider associations.
    #[serde(default = "AgentConfig::default_models")]
    pub models: Vec<ModelInfo>,
}

/// Read `[agent.providers]` on top of the built-in providers, so a config
/// that names one provider keeps every other default.
fn deserialize_providers<'de, D>(
    deserializer: D,
) -> Result<HashMap<String, ProviderConfig>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let mut providers = registry::default_providers();
    providers.extend(HashMap::<String, ProviderConfig>::deserialize(
        deserializer,
    )?);
    Ok(providers)
}

impl AgentConfig {
    /// Default Manifold registry URL.
    fn default_manifold_url() -> String {
        "https://manifold.omni.dev".to_string()
    }

    /// Get the default model definitions.
    fn default_models() -> Vec<ModelInfo> {
        registry::default_models()
    }

    /// Look up the provider for a model.
    ///
    /// First checks the models registry (case-insensitive), then falls back to prefix detection.
    #[must_use]
    pub fn provider_for_model(&self, model_id: &str) -> Option<&str> {
        let model_lower = model_id.to_lowercase();
        // Check models registry (case-insensitive)
        if let Some(info) = self
            .models
            .iter()
            .find(|m| m.id.to_lowercase() == model_lower)
        {
            return Some(&info.provider);
        }
        // Fallback: detect by prefix
        registry::detect_provider_by_prefix(model_id)
    }

    /// Create a provider by name.
    ///
    /// # Errors
    ///
    /// Returns error if the provider is unknown or required API key is missing.
    pub fn create_provider_by_name(&self, name: &str) -> anyhow::Result<Box<dyn LlmProvider>> {
        let config = self.providers.get(name).ok_or_else(|| {
            anyhow::anyhow!("unknown provider '{name}', check [agent.providers] config")
        })?;

        Self::build_registry().create_provider(name, config)
    }

    /// Get the default agent definitions.
    fn default_agents() -> HashMap<String, AgentDefinition> {
        let mut agents = HashMap::new();

        agents.insert(
            "build".to_string(),
            AgentDefinition {
                description: "Full access for implementation".to_string(),
                model: None,
                permissions: AgentPermissions::default(),
            },
        );

        agents.insert(
            "plan".to_string(),
            AgentDefinition {
                description: "Read-only exploration for planning".to_string(),
                model: None,
                permissions: AgentPermissions::plan_mode(),
            },
        );

        agents
    }

    /// Get the current agent definition.
    #[must_use]
    pub fn current_agent(&self, agent_name: &str) -> Option<&AgentDefinition> {
        self.agents.get(agent_name)
    }

    /// Get the model for a specific agent (falls back to default model).
    #[must_use]
    pub fn model_for_agent(&self, agent_name: &str) -> &str {
        self.agents
            .get(agent_name)
            .and_then(|a| a.model.as_deref())
            .unwrap_or(&self.model)
    }

    /// Get the default provider configurations.
    ///
    /// Get the default provider configurations
    fn default_providers() -> HashMap<String, ProviderConfig> {
        registry::default_providers()
    }

    /// Discover models from synapse and merge into the model registry.
    ///
    /// Returns `true` if synapse was reachable and models were discovered.
    pub async fn discover_synapse_models(&mut self) -> bool {
        let Some(synapse_config) = self.providers.get("synapse") else {
            return false;
        };

        let base_url = synapse_base_url(synapse_config);

        let Ok(client) = SynapseClient::new(base_url) else {
            return false;
        };

        let client = if let Some(key) = resolve_api_key(synapse_config) {
            client.with_api_key(key)
        } else {
            client
        };

        match client.list_models().await {
            Ok(models) => {
                for model in models {
                    if !self.models.iter().any(|m| m.id == model.id) {
                        self.models.push(ModelInfo {
                            id: model.id,
                            provider: "synapse".to_string(),
                        });
                    }
                }
                true
            }
            Err(e) => {
                tracing::warn!("synapse model discovery failed: {e}");
                false
            }
        }
    }

    /// Create a Synapse client if the provider is configured
    ///
    /// Returns `None` if synapse is not in the providers table or the client
    /// cannot be constructed.
    #[must_use]
    pub fn create_synapse_client(&self) -> Option<std::sync::Arc<SynapseClient>> {
        let config = self.providers.get("synapse")?;
        let base_url = synapse_base_url(config);
        let client = SynapseClient::new(base_url).ok()?;
        let client = if let Some(key) = resolve_api_key(config) {
            client.with_api_key(key)
        } else {
            client
        };
        Some(std::sync::Arc::new(client))
    }

    /// Build a provider registry with the synapse factory registered
    fn build_registry() -> ProviderRegistry {
        let mut registry = ProviderRegistry::new();

        registry.register_factory(
            "synapse",
            Box::new(|_name, config| {
                let base_url = synapse_base_url(config);
                let client = SynapseClient::new(base_url)
                    .map_err(|e| anyhow::anyhow!("failed to create Synapse client: {e}"))?;
                let client = if let Some(key) = resolve_api_key(config) {
                    client.with_api_key(key)
                } else {
                    tracing::warn!(
                        "no Synapse API key configured; set SYNAPSE_API_KEY or \
                         add api_key under [agent.providers.synapse] in config"
                    );
                    client
                };
                Ok(Box::new(client) as Box<dyn LlmProvider>)
            }),
        );

        registry
    }

    /// Create the configured LLM provider.
    ///
    /// # Errors
    ///
    /// Returns error if the provider is unknown or required API key is missing.
    pub fn create_provider(&self) -> anyhow::Result<Box<dyn LlmProvider>> {
        let config = self.providers.get(&self.provider).ok_or_else(|| {
            anyhow::anyhow!(
                "unknown provider '{}', check [agent.providers] config",
                self.provider
            )
        })?;

        Self::build_registry().create_provider(&self.provider, config)
    }

    /// Create the configured provider with synapse fallback.
    ///
    /// If synapse is the active provider and discovery failed (unreachable),
    /// falls back to anthropic.
    ///
    /// # Errors
    ///
    /// Returns error if neither the primary nor fallback provider can be created.
    pub async fn create_provider_with_fallback(&mut self) -> anyhow::Result<Box<dyn LlmProvider>> {
        let synapse_reachable = self.discover_synapse_models().await;

        if self.provider == "synapse" && !synapse_reachable {
            tracing::warn!("synapse is unreachable, falling back to anthropic");
            self.provider = "anthropic".to_string();
        }

        self.create_provider()
    }

    /// Create an agent from this config with persona and knowledge
    ///
    /// Loads the configured persona, resolves knowledge packs, and
    /// constructs an agent with full project context. Provider creation
    /// is handled by the caller since the strategy varies by interface
    /// (e.g. CLI uses fallback logic, TUI/API use best-effort).
    pub async fn create_agent(&self, provider: Box<dyn LlmProvider>) -> crate::core::Agent {
        let (persona_prompt, knowledge_chunks) = self.load_persona_knowledge().await;
        let mut agent = crate::core::Agent::with_context(
            provider,
            &self.model,
            self.max_tokens,
            Some(&persona_prompt),
            &knowledge_chunks,
        );

        if let Some(embedder) = self.try_create_embedder() {
            tracing::debug!("embedder enabled for semantic knowledge retrieval");
            agent.set_embedder(embedder);
        }

        if let Some(condenser) = self.try_create_condenser() {
            tracing::debug!("query condenser enabled for retrieval query rewriting");
            agent.set_condenser(condenser);
        }

        if let Some(reranker) = self.try_create_reranker() {
            tracing::debug!("cross-encoder reranker enabled for knowledge retrieval");
            agent.set_reranker(reranker);
        }

        agent
    }

    /// Resolve where retrieval AI goes and with which key
    ///
    /// A real `OpenAI` key (bring your own key) goes direct to `OpenAI`. A
    /// Synapse key goes only to the configured Synapse gateway, the same one
    /// chat uses, with provider-prefixed model ids; it is never sent to a
    /// third-party vendor, even when it was stored on the `openai` provider
    pub fn retrieval_route(&self) -> Option<RetrievalRoute> {
        use agent_core::knowledge::{OPENAI_BASE_URL, is_synapse_key};

        let key_of = |name: &str| {
            self.providers
                .get(name)
                .and_then(resolve_api_key)
                .map(|key| key.trim().to_string())
                .filter(|key| !key.is_empty())
        };
        let openai_key = key_of("openai");

        if let Some(key) = openai_key.clone().filter(|key| !is_synapse_key(key)) {
            let base_url = self
                .providers
                .get("openai")
                .and_then(|p| p.base_url.clone())
                .unwrap_or_else(|| OPENAI_BASE_URL.to_string());
            return Some(RetrievalRoute {
                api_key: key,
                base_url: base_url.trim_end_matches('/').to_string(),
                embedding_model: OPENAI_EMBEDDING_MODEL.to_string(),
                condense_model: OPENAI_CONDENSE_MODEL.to_string(),
            });
        }

        let key = key_of("synapse").or(openai_key)?;
        let gateway = self
            .providers
            .get("synapse")
            .map_or(DEFAULT_SYNAPSE_GATEWAY_URL, synapse_base_url);
        Some(RetrievalRoute {
            api_key: key,
            base_url: format!("{}/v1", gateway.trim_end_matches('/')),
            embedding_model: SYNAPSE_EMBEDDING_MODEL.to_string(),
            condense_model: SYNAPSE_CONDENSE_MODEL.to_string(),
        })
    }

    /// Try to create an embedder for semantic knowledge retrieval
    fn try_create_embedder(&self) -> Option<agent_core::knowledge::Embedder> {
        let route = self.retrieval_route()?;
        agent_core::knowledge::Embedder::with_config(
            route.api_key,
            route.embedding_model,
            route.base_url,
        )
        .inspect_err(|e| tracing::warn!(error = %e, "embedder disabled"))
        .ok()
    }

    /// Try to create a query condenser, routed like the embedder
    fn try_create_condenser(&self) -> Option<Box<dyn agent_core::knowledge::QueryCondenser>> {
        let route = self.retrieval_route()?;
        let condenser = agent_core::knowledge::LlmCondenser::with_config(
            route.api_key,
            route.condense_model,
            route.base_url,
        )
        .inspect_err(|e| tracing::warn!(error = %e, "query condenser disabled"))
        .ok()?;

        Some(Box::new(condenser))
    }

    /// Try to create a cross-encoder reranker
    ///
    /// Checks the cohere provider config first, then falls back to
    /// `COHERE_API_KEY` env var for zero-config Cohere usage
    fn try_create_reranker(&self) -> Option<Box<dyn agent_core::knowledge::Reranker>> {
        if let Some(config) = self.providers.get("cohere") {
            if let Some(key) = resolve_api_key(config) {
                let reranker = if let Some(base_url) = &config.base_url {
                    agent_core::knowledge::ApiReranker::with_config(
                        key,
                        "rerank-v3.5".to_string(),
                        base_url.clone(),
                    )
                } else {
                    agent_core::knowledge::ApiReranker::cohere(key)
                };

                return reranker
                    .ok()
                    .map(|r| Box::new(r) as Box<dyn agent_core::knowledge::Reranker>);
            }
        }

        // Fall back to env var
        let key = std::env::var("COHERE_API_KEY").ok()?;
        agent_core::knowledge::ApiReranker::cohere(key)
            .ok()
            .map(|r| Box::new(r) as Box<dyn agent_core::knowledge::Reranker>)
    }

    /// Load the configured persona and resolve its knowledge packs
    ///
    /// Returns the persona system prompt and merged knowledge chunks.
    /// Knowledge pack resolution is best-effort: failures are logged
    /// but do not prevent the agent from starting.
    async fn load_persona_knowledge(&self) -> (String, Vec<crate::config::KnowledgeChunk>) {
        let persona = crate::config::persona::load_persona(&self.persona).unwrap_or_else(|e| {
            tracing::warn!(error = %e, "failed to load persona, using default");
            crate::config::persona::Persona::default()
        });

        let prompt = persona.build_system_prompt();

        let chunks =
            agent_core::knowledge::resolve_and_merge(&persona.knowledge, &self.manifold_url)
                .await
                .unwrap_or_else(|e| {
                    tracing::warn!(error = %e, "failed to resolve knowledge packs");
                    persona.knowledge.inline.clone()
                });

        (prompt, chunks)
    }
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            provider: "anthropic".to_string(),
            model: "claude-sonnet-5-5".to_string(),
            max_tokens: 8192,
            persona: "orin".to_string(),
            default_agent: "build".to_string(),
            manifold_url: Self::default_manifold_url(),
            providers: Self::default_providers(),
            agents: Self::default_agents(),
            models: Self::default_models(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_providers_exist() {
        let config = AgentConfig::default();
        assert!(config.providers.contains_key("anthropic"));
        assert!(config.providers.contains_key("openai"));
        assert!(config.providers.contains_key("ollama"));
    }

    #[test]
    fn configured_providers_add_to_the_defaults() {
        let config: Config = toml::from_str(
            "[agent.providers.local]\ntype = \"openai\"\nbase_url = \"http://127.0.0.1:8080/v1\"\n",
        )
        .unwrap();
        let providers = &config.agent.providers;
        assert_eq!(
            providers.get("local").unwrap().base_url.as_deref(),
            Some("http://127.0.0.1:8080/v1")
        );
        for name in ["anthropic", "openai", "synapse", "ollama"] {
            assert!(providers.contains_key(name), "{name} missing");
        }
    }

    #[test]
    fn configured_provider_overrides_its_default() {
        let config: Config = toml::from_str(
            "[agent.providers.ollama]\ntype = \"openai\"\nbase_url = \"http://gpu-box:11434/v1\"\n",
        )
        .unwrap();
        assert_eq!(
            config
                .agent
                .providers
                .get("ollama")
                .unwrap()
                .base_url
                .as_deref(),
            Some("http://gpu-box:11434/v1")
        );
    }

    #[test]
    fn default_provider_is_anthropic() {
        let config = AgentConfig::default();
        assert_eq!(config.provider, "anthropic");
    }

    #[test]
    fn ollama_has_base_url() {
        let config = AgentConfig::default();
        let ollama = config.providers.get("ollama").unwrap();
        assert_eq!(
            ollama.base_url,
            Some("http://localhost:11434/v1".to_string())
        );
    }

    #[test]
    fn resolve_api_key_from_direct_value() {
        let config = ProviderConfig {
            api_type: ProviderApiType::OpenAi,
            base_url: None,
            api_key_env: None,
            api_key: Some("sk-direct".to_string()),
        };
        assert_eq!(resolve_api_key(&config), Some("sk-direct".to_string()));
    }

    #[test]
    fn unknown_provider_returns_error() {
        let config = AgentConfig {
            provider: "nonexistent".to_string(),
            ..Default::default()
        };
        let result = config.create_provider();
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(err.to_string().contains("unknown provider"));
    }

    #[test]
    fn default_agents_exist() {
        let config = AgentConfig::default();
        assert!(config.agents.contains_key("build"));
        assert!(config.agents.contains_key("plan"));
    }

    #[test]
    fn default_agent_is_build() {
        let config = AgentConfig::default();
        assert_eq!(config.default_agent, "build");
    }

    #[test]
    fn plan_agent_has_deny_permissions() {
        let config = AgentConfig::default();
        let plan = config.agents.get("plan").unwrap();
        assert_eq!(plan.permissions.edit, PermissionPreset::Deny);
        assert_eq!(plan.permissions.write, PermissionPreset::Deny);
        assert_eq!(plan.permissions.bash_write, PermissionPreset::Deny);
        assert_eq!(plan.permissions.bash_read, PermissionPreset::Allow);
    }

    #[test]
    fn build_agent_has_ask_permissions() {
        let config = AgentConfig::default();
        let build = config.agents.get("build").unwrap();
        assert_eq!(build.permissions.edit, PermissionPreset::Ask);
        assert_eq!(build.permissions.write, PermissionPreset::Ask);
    }

    #[test]
    fn model_for_agent_uses_override() {
        let mut config = AgentConfig::default();
        config.agents.get_mut("plan").unwrap().model = Some("custom-model".to_string());
        assert_eq!(config.model_for_agent("plan"), "custom-model");
        assert_eq!(config.model_for_agent("build"), config.model);
    }

    #[test]
    fn kimi_provider_exists() {
        let config = AgentConfig::default();
        assert!(config.providers.contains_key("kimi"));
    }

    #[test]
    fn kimi_has_correct_base_url() {
        let config = AgentConfig::default();
        let kimi = config.providers.get("kimi").unwrap();
        assert_eq!(
            kimi.base_url,
            Some("https://api.moonshot.cn/v1".to_string())
        );
        assert_eq!(kimi.api_type, ProviderApiType::OpenAi);
    }

    #[test]
    fn provider_for_model_detects_kimi() {
        let config = AgentConfig::default();
        assert_eq!(config.provider_for_model("kimi-k2.5"), Some("kimi"));
        assert_eq!(config.provider_for_model("moonshot-v1-128k"), Some("kimi"));
        assert_eq!(config.provider_for_model("KIMI-K2.5"), Some("kimi"));
    }

    #[test]
    fn synapse_key_must_carry_the_prefix() {
        assert_eq!(
            normalize_synapse_key("  synapse_abc123\n").unwrap(),
            "synapse_abc123"
        );
        assert!(normalize_synapse_key("").is_err());
        assert!(normalize_synapse_key("synapse_").is_err());
        assert!(normalize_synapse_key("sk-ant-123").is_err());
        assert!(normalize_synapse_key("eyJhbGciOi.jwt.token").is_err());
        assert!(normalize_synapse_key("synapse_abc def").is_err());
    }

    #[test]
    fn set_synapse_key_stores_key_and_activates_synapse() {
        let mut config = Config::default();
        config.auth.access_token = Some("legacy-session".to_string());
        config.set_synapse_key("synapse_abc".to_string());

        let synapse = config.agent.providers.get("synapse").unwrap();
        assert_eq!(synapse.api_key.as_deref(), Some("synapse_abc"));
        assert_eq!(resolve_api_key(synapse).as_deref(), Some("synapse_abc"));
        assert_eq!(config.agent.provider, "synapse");
        assert_eq!(config.agent.model, "anthropic/claude-sonnet-5-5");
        assert_eq!(config.auth.access_token, None);
    }

    #[test]
    fn set_synapse_key_restores_a_missing_synapse_provider() {
        let mut config = Config::default();
        config.agent.providers.clear();
        config.set_synapse_key("synapse_abc".to_string());
        let synapse = config.agent.providers.get("synapse").unwrap();
        assert_eq!(synapse.api_type, ProviderApiType::Synapse);
        assert_eq!(
            config.synapse_gateway_url(),
            "https://gateway.synapse.omni.dev"
        );
    }

    #[test]
    fn clear_synapse_key_reverts_to_the_default_provider() {
        let mut config = Config::default();
        config.set_synapse_key("synapse_abc".to_string());
        config.clear_synapse_key();
        assert_eq!(config.agent.providers.get("synapse").unwrap().api_key, None);
        assert_eq!(config.agent.provider, "anthropic");
        assert_eq!(config.agent.model, "claude-sonnet-5-5");
    }

    #[test]
    fn legacy_session_token_parses_but_is_never_written() {
        let config: Config = toml::from_str("[auth]\naccess_token = \"old\"\n").unwrap();
        assert_eq!(config.auth.access_token.as_deref(), Some("old"));
        let written = toml::to_string_pretty(&config).unwrap();
        assert!(!written.contains("access_token"));
    }

    #[test]
    fn synapse_provider_uses_named_type() {
        let config = AgentConfig::default();
        let synapse = config.providers.get("synapse").unwrap();
        assert_eq!(synapse.api_type, ProviderApiType::Synapse);
    }

    /// Provider config with a direct key and no env var, so tests never
    /// depend on the caller's environment
    fn keyed(
        api_type: ProviderApiType,
        base_url: Option<&str>,
        key: Option<&str>,
    ) -> ProviderConfig {
        ProviderConfig {
            api_type,
            base_url: base_url.map(String::from),
            api_key_env: None,
            api_key: key.map(String::from),
        }
    }

    fn retrieval_config(
        openai: Option<ProviderConfig>,
        synapse: Option<ProviderConfig>,
    ) -> AgentConfig {
        let mut providers = HashMap::new();
        if let Some(openai) = openai {
            providers.insert("openai".to_string(), openai);
        }
        if let Some(synapse) = synapse {
            providers.insert("synapse".to_string(), synapse);
        }
        AgentConfig {
            providers,
            ..Default::default()
        }
    }

    const GATEWAY: &str = "https://gateway.synapse.omni.dev";

    #[test]
    fn synapse_key_routes_embeddings_to_the_gateway() {
        let config = retrieval_config(
            Some(keyed(ProviderApiType::OpenAi, None, None)),
            Some(keyed(
                ProviderApiType::Synapse,
                Some(GATEWAY),
                Some("synapse_abc"),
            )),
        );

        let route = config.retrieval_route().unwrap();
        assert_eq!(route.api_key, "synapse_abc");
        assert_eq!(route.base_url, "https://gateway.synapse.omni.dev/v1");
        assert_eq!(route.embedding_model, "openai/text-embedding-3-small");
        assert_eq!(route.condense_model, "openai/gpt-4o-mini");

        let embedder = config.try_create_embedder().unwrap();
        assert_eq!(
            embedder.endpoint_url(),
            "https://gateway.synapse.omni.dev/v1/embeddings"
        );
        assert_eq!(embedder.model(), "openai/text-embedding-3-small");
    }

    #[test]
    fn synapse_key_works_without_an_openai_provider() {
        let config = retrieval_config(
            None,
            Some(keyed(
                ProviderApiType::Synapse,
                Some(GATEWAY),
                Some("synapse_abc"),
            )),
        );
        let embedder = config.try_create_embedder().unwrap();
        assert_eq!(
            embedder.endpoint_url(),
            "https://gateway.synapse.omni.dev/v1/embeddings"
        );
    }

    #[test]
    fn synapse_retrieval_uses_the_chat_gateway_url() {
        // Same base URL the chat client uses, including a self-hosted gateway
        let config = retrieval_config(
            None,
            Some(keyed(
                ProviderApiType::Synapse,
                Some("http://localhost:6000/"),
                Some("synapse_abc"),
            )),
        );
        assert_eq!(
            config.retrieval_route().unwrap().base_url,
            "http://localhost:6000/v1"
        );

        let config = retrieval_config(
            None,
            Some(keyed(ProviderApiType::Synapse, None, Some("synapse_abc"))),
        );
        let synapse = config.providers.get("synapse").unwrap();
        assert_eq!(
            config.retrieval_route().unwrap().base_url,
            format!("{}/v1", synapse_base_url(synapse))
        );
    }

    #[test]
    fn vendor_key_goes_direct_to_the_vendor() {
        let config = retrieval_config(
            Some(keyed(ProviderApiType::OpenAi, None, Some("sk-byok"))),
            Some(keyed(
                ProviderApiType::Synapse,
                Some(GATEWAY),
                Some("synapse_abc"),
            )),
        );

        let route = config.retrieval_route().unwrap();
        assert_eq!(route.api_key, "sk-byok");
        assert_eq!(route.base_url, "https://api.openai.com/v1");
        assert_eq!(route.embedding_model, "text-embedding-3-small");

        let embedder = config.try_create_embedder().unwrap();
        assert_eq!(
            embedder.endpoint_url(),
            "https://api.openai.com/v1/embeddings"
        );
    }

    #[test]
    fn synapse_key_in_the_openai_slot_still_goes_to_the_gateway() {
        let config = retrieval_config(
            Some(keyed(ProviderApiType::OpenAi, None, Some("synapse_abc"))),
            Some(keyed(ProviderApiType::Synapse, Some(GATEWAY), None)),
        );
        let route = config.retrieval_route().unwrap();
        assert_eq!(route.api_key, "synapse_abc");
        assert_eq!(route.base_url, "https://gateway.synapse.omni.dev/v1");
    }

    #[test]
    fn no_key_means_no_retrieval_ai() {
        let config = retrieval_config(
            Some(keyed(ProviderApiType::OpenAi, None, None)),
            Some(keyed(ProviderApiType::Synapse, Some(GATEWAY), Some(""))),
        );
        assert!(config.retrieval_route().is_none());
        assert!(config.try_create_embedder().is_none());
    }

    #[test]
    fn synapse_key_is_never_sent_to_a_non_synapse_host() {
        let openai_slots = [
            None,
            Some(keyed(ProviderApiType::OpenAi, None, None)),
            Some(keyed(
                ProviderApiType::OpenAi,
                None,
                Some("synapse_in_openai"),
            )),
            Some(keyed(
                ProviderApiType::OpenAi,
                Some("https://api.openai.com/v1"),
                Some("synapse_in_openai"),
            )),
        ];
        let synapse_slots = [
            None,
            Some(keyed(
                ProviderApiType::Synapse,
                Some(GATEWAY),
                Some("synapse_abc"),
            )),
            Some(keyed(ProviderApiType::Synapse, None, Some("synapse_abc"))),
            Some(keyed(ProviderApiType::Synapse, Some(GATEWAY), None)),
        ];

        for openai in &openai_slots {
            for synapse in &synapse_slots {
                let config = retrieval_config(openai.clone(), synapse.clone());
                let Some(route) = config.retrieval_route() else {
                    continue;
                };
                assert!(
                    agent_core::knowledge::is_synapse_key(&route.api_key),
                    "only Synapse keys are configured here: {route:?}"
                );
                let gateway = config
                    .providers
                    .get("synapse")
                    .map_or(DEFAULT_SYNAPSE_GATEWAY_URL, synapse_base_url);
                assert_eq!(
                    route.base_url,
                    format!("{}/v1", gateway.trim_end_matches('/'))
                );
                assert!(!agent_core::knowledge::is_vendor_host(&route.base_url));

                if let Some(embedder) = config.try_create_embedder() {
                    assert!(!agent_core::knowledge::is_vendor_host(
                        &embedder.endpoint_url()
                    ));
                }
            }
        }
    }
}
