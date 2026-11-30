//! Model-aware token pricing
//!
//! Provides per-model cost estimates instead of assuming a single hardcoded
//! price for every model. Unknown models and local providers resolve to zero

/// Per-million-token pricing for a model
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TokenPricing {
    /// Cost per million input tokens (USD)
    pub input_per_mtok: f64,
    /// Cost per million output tokens (USD)
    pub output_per_mtok: f64,
}

impl TokenPricing {
    /// Zero pricing (local or unknown models)
    pub const ZERO: Self = Self {
        input_per_mtok: 0.0,
        output_per_mtok: 0.0,
    };

    /// Calculate the total cost in USD for a given number of tokens
    #[must_use]
    pub fn cost(&self, input_tokens: u32, output_tokens: u32) -> f64 {
        f64::from(input_tokens).mul_add(
            self.input_per_mtok,
            f64::from(output_tokens) * self.output_per_mtok,
        ) / 1_000_000.0
    }
}

/// Local providers that never incur API costs
const LOCAL_PROVIDERS: &[&str] = &["ollama", "lmstudio"];

/// Look up pricing for a model/provider combination
///
/// Short-circuits to zero for local providers. For remote providers, uses
/// prefix matching on the model name. Unknown models resolve to
/// `TokenPricing::ZERO` rather than returning a potentially wrong estimate.
#[must_use]
pub fn lookup_pricing(model: &str, provider: &str) -> TokenPricing {
    // Local providers are always free
    if LOCAL_PROVIDERS
        .iter()
        .any(|p| provider.eq_ignore_ascii_case(p))
    {
        return TokenPricing::ZERO;
    }

    let model_lower = model.to_lowercase();

    // Anthropic (current generations first, since "opus-5" also matches "opus-5-5")
    if model_lower.contains("opus-5-5") {
        return TokenPricing {
            input_per_mtok: 4.0,
            output_per_mtok: 20.0,
        };
    }
    if model_lower.contains("opus-5")
        || model_lower.contains("opus-4-5")
        || model_lower.contains("opus-4-6")
        || model_lower.contains("opus-4-7")
        || model_lower.contains("opus-4-8")
    {
        return TokenPricing {
            input_per_mtok: 5.0,
            output_per_mtok: 25.0,
        };
    }
    if model_lower.contains("sonnet-5") {
        return TokenPricing {
            input_per_mtok: 2.0,
            output_per_mtok: 10.0,
        };
    }
    // Prompts up to 100K tokens; longer prompts bill higher and are not modeled here
    if model_lower.contains("haiku-5-5") {
        return TokenPricing {
            input_per_mtok: 0.10,
            output_per_mtok: 0.50,
        };
    }
    if model_lower.contains("haiku-4-5") {
        return TokenPricing {
            input_per_mtok: 1.0,
            output_per_mtok: 5.0,
        };
    }
    // Claude Opus 4 and 4.1, Haiku 3 and 3.5, and Sonnet 3.x are retired, so they
    // have no rows, see https://platform.claude.com/docs/en/about-claude/model-deprecations
    // Sonnet 4.6 (Sonnet 4 and 4.5 are retired)
    if model_lower.contains("sonnet-4") || model_lower.contains("sonnet4") {
        return TokenPricing {
            input_per_mtok: 3.0,
            output_per_mtok: 15.0,
        };
    }

    // OpenAI
    // o1, o1-mini, o3-mini, o4-mini, and gpt-4-turbo are retired and replaced by
    // gpt-5.6-sol and gpt-5.6-terra, see https://developers.openai.com/api/docs/deprecations
    // Standard short-context rates from https://developers.openai.com/api/docs/pricing
    if model_lower.starts_with("gpt-5.6-sol") {
        return TokenPricing {
            input_per_mtok: 4.0,
            output_per_mtok: 20.0,
        };
    }
    if model_lower.starts_with("gpt-5.6-terra") {
        return TokenPricing {
            input_per_mtok: 2.0,
            output_per_mtok: 12.0,
        };
    }
    // o3 itself is still offered, but o3-mini is retired
    if model_lower.starts_with("o3") && !model_lower.starts_with("o3-mini") {
        return TokenPricing {
            input_per_mtok: 10.0,
            output_per_mtok: 40.0,
        };
    }
    if model_lower.starts_with("gpt-4o-mini") {
        return TokenPricing {
            input_per_mtok: 0.15,
            output_per_mtok: 0.60,
        };
    }
    if model_lower.starts_with("gpt-4o") {
        return TokenPricing {
            input_per_mtok: 2.50,
            output_per_mtok: 10.0,
        };
    }

    // Google
    // Gemini 1.5, 2.0, and 2.5 are retired for the 3.x models below, see
    // https://aistudio.google.com/docs/deprecations
    // Standard paid rates from https://aistudio.google.com/docs/pricing
    if model_lower.contains("gemini-3.1-flash-lite") {
        return TokenPricing {
            input_per_mtok: 0.25,
            output_per_mtok: 1.50,
        };
    }
    if model_lower.contains("gemini-3.5-flash-lite") {
        return TokenPricing {
            input_per_mtok: 0.30,
            output_per_mtok: 2.50,
        };
    }
    // Rates through 2026-12-31, rising to $1.50 / $7.50 on 2027-01-01
    if model_lower.contains("gemini-3.6-flash") || model_lower.contains("gemini-3.8-flash") {
        return TokenPricing {
            input_per_mtok: 0.75,
            output_per_mtok: 3.75,
        };
    }
    // Prompts up to 200K tokens; longer prompts bill higher and are not modeled here
    if model_lower.contains("gemini-3.1-pro") {
        return TokenPricing {
            input_per_mtok: 2.0,
            output_per_mtok: 12.0,
        };
    }

    // Mistral
    if model_lower.starts_with("mistral-large") {
        return TokenPricing {
            input_per_mtok: 2.0,
            output_per_mtok: 6.0,
        };
    }
    if model_lower.starts_with("codestral") {
        return TokenPricing {
            input_per_mtok: 0.30,
            output_per_mtok: 0.90,
        };
    }

    // Open-weight models (typically served locally or at zero marginal cost)
    if model_lower.starts_with("llama") || model_lower.starts_with("mixtral") {
        return TokenPricing::ZERO;
    }

    // Unknown model — zero is safer than a wrong estimate
    TokenPricing::ZERO
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retired_models_have_no_pricing() {
        for (model, provider) in [
            ("claude-opus-4-20250514", "anthropic"),
            ("claude-opus-4-1-20250805", "anthropic"),
            ("claude-3-opus-20240229", "anthropic"),
            ("claude-3-5-haiku-20241022", "anthropic"),
            ("claude-3-haiku-20240307", "anthropic"),
            ("claude-3-5-sonnet-20241022", "anthropic"),
            ("claude-3-7-sonnet-20250219", "anthropic"),
            ("o1", "openai"),
            ("o1-mini", "openai"),
            ("o3-mini", "openai"),
            ("o4-mini", "openai"),
            ("gpt-4-turbo", "openai"),
            ("gemini-2.0-flash", "google"),
            ("gemini-1.5-pro", "google"),
            ("gemini-2.5-flash", "google"),
            ("gemini-2.5-pro", "google"),
        ] {
            assert_eq!(
                lookup_pricing(model, provider),
                TokenPricing::ZERO,
                "retired model still priced: {model}"
            );
        }
    }

    #[test]
    fn opus_4_8_replacement_priced() {
        let p = lookup_pricing("claude-opus-4-8", "anthropic");
        assert_eq!(p.input_per_mtok, 5.0);
        assert_eq!(p.output_per_mtok, 25.0);
    }

    #[test]
    fn current_anthropic_models() {
        let p = lookup_pricing("claude-opus-5-5", "anthropic");
        assert_eq!(p.input_per_mtok, 4.0);
        assert_eq!(p.output_per_mtok, 20.0);

        let p = lookup_pricing("claude-opus-5", "anthropic");
        assert_eq!(p.input_per_mtok, 5.0);
        assert_eq!(p.output_per_mtok, 25.0);

        let p = lookup_pricing("claude-opus-4-6", "anthropic");
        assert_eq!(p.input_per_mtok, 5.0);
        assert_eq!(p.output_per_mtok, 25.0);

        let p = lookup_pricing("claude-sonnet-5-5", "anthropic");
        assert_eq!(p.input_per_mtok, 2.0);
        assert_eq!(p.output_per_mtok, 10.0);

        let p = lookup_pricing("anthropic/claude-sonnet-5-5", "synapse");
        assert_eq!(p.input_per_mtok, 2.0);

        let p = lookup_pricing("claude-sonnet-4-6", "anthropic");
        assert_eq!(p.input_per_mtok, 3.0);
        assert_eq!(p.output_per_mtok, 15.0);

        let p = lookup_pricing("claude-haiku-5-5", "anthropic");
        assert_eq!(p.input_per_mtok, 0.10);
        assert_eq!(p.output_per_mtok, 0.50);

        let p = lookup_pricing("claude-haiku-4-5-20251001", "anthropic");
        assert_eq!(p.input_per_mtok, 1.0);
        assert_eq!(p.output_per_mtok, 5.0);
    }

    #[test]
    fn known_openai_models() {
        let p = lookup_pricing("gpt-4o", "openai");
        assert_eq!(p.input_per_mtok, 2.50);

        let p = lookup_pricing("gpt-4o-mini", "openai");
        assert_eq!(p.input_per_mtok, 0.15);

        let p = lookup_pricing("gpt-5.6-sol", "openai");
        assert_eq!(p.input_per_mtok, 4.0);
        assert_eq!(p.output_per_mtok, 20.0);

        let p = lookup_pricing("gpt-5.6-terra", "openai");
        assert_eq!(p.input_per_mtok, 2.0);
        assert_eq!(p.output_per_mtok, 12.0);

        let p = lookup_pricing("o3", "openai");
        assert_eq!(p.input_per_mtok, 10.0);
    }

    #[test]
    fn known_google_models() {
        let p = lookup_pricing("gemini-3.6-flash", "google");
        assert_eq!(p.input_per_mtok, 0.75);
        assert_eq!(p.output_per_mtok, 3.75);

        let p = lookup_pricing("gemini-3.8-flash", "google");
        assert_eq!(p.input_per_mtok, 0.75);

        let p = lookup_pricing("gemini-3.5-flash-lite", "google");
        assert_eq!(p.input_per_mtok, 0.30);
        assert_eq!(p.output_per_mtok, 2.50);

        let p = lookup_pricing("gemini-3.1-flash-lite", "google");
        assert_eq!(p.input_per_mtok, 0.25);
        assert_eq!(p.output_per_mtok, 1.50);

        let p = lookup_pricing("gemini-3.1-pro-preview", "google");
        assert_eq!(p.input_per_mtok, 2.0);
        assert_eq!(p.output_per_mtok, 12.0);
    }

    #[test]
    fn known_mistral_models() {
        let p = lookup_pricing("mistral-large-latest", "mistral");
        assert_eq!(p.input_per_mtok, 2.0);

        let p = lookup_pricing("codestral-latest", "mistral");
        assert_eq!(p.input_per_mtok, 0.30);
    }

    #[test]
    fn unknown_model_returns_zero() {
        let p = lookup_pricing("some-unknown-model", "some-provider");
        assert_eq!(p, TokenPricing::ZERO);
    }

    #[test]
    fn local_providers_return_zero() {
        let p = lookup_pricing("claude-sonnet-5-5", "ollama");
        assert_eq!(p, TokenPricing::ZERO);

        let p = lookup_pricing("gpt-4o", "lmstudio");
        assert_eq!(p, TokenPricing::ZERO);

        // Case-insensitive
        let p = lookup_pricing("anything", "Ollama");
        assert_eq!(p, TokenPricing::ZERO);
    }

    #[test]
    fn open_weight_models_are_zero() {
        let p = lookup_pricing("llama-3.1-70b", "together");
        assert_eq!(p, TokenPricing::ZERO);

        let p = lookup_pricing("mixtral-8x7b", "together");
        assert_eq!(p, TokenPricing::ZERO);
    }

    #[test]
    fn prefix_matching_works() {
        // Model IDs with date suffixes should still match
        let p = lookup_pricing("gpt-4o-2024-08-06", "openai");
        assert_eq!(p.input_per_mtok, 2.50);

        let p = lookup_pricing("claude-haiku-4-5-20251001", "anthropic");
        assert_eq!(p.input_per_mtok, 1.0);
    }

    #[test]
    fn cost_calculation() {
        let p = TokenPricing {
            input_per_mtok: 3.0,
            output_per_mtok: 15.0,
        };
        // 1000 input + 500 output
        let cost = p.cost(1000, 500);
        // (1000 * 3.0 + 500 * 15.0) / 1_000_000 = (3000 + 7500) / 1_000_000 = 0.0105
        assert!((cost - 0.0105).abs() < 1e-10);
    }

    #[test]
    fn zero_pricing_costs_nothing() {
        let cost = TokenPricing::ZERO.cost(100_000, 50_000);
        assert_eq!(cost, 0.0);
    }
}
