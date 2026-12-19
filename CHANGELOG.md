# Changelog

## 0.7.1

### Patch Changes

- [#71](https://github.com/omnidotdev/cli/pull/71) [`f8c99e2`](https://github.com/omnidotdev/cli/commit/f8c99e27676dd0561d3e982addb134d3969df6e8) Thanks [@coopbri](https://github.com/coopbri)! - Adding a provider under `[agent.providers]` in your config no longer hides the built-in providers: your entries now add to them or override the ones with the same name.

## 0.7.0

### Minor Changes

- [#49](https://github.com/omnidotdev/cli/pull/49) [`6f04ee5`](https://github.com/omnidotdev/cli/commit/6f04ee5fc321974cf501cca63ec0c6ae6edd8fa1) Thanks [@coopbri](https://github.com/coopbri)! - `omni auth login` now connects the CLI to cloud Synapse with a Synapse API key (hidden prompt or stdin, checked against the gateway, stored on the `synapse` provider with owner-only file permissions) and makes Synapse the active provider. The old email and password sign-in stored a session token the gateway never accepted, so cloud usage could not work or bill; that flow and the unused bearer-token path are removed. `omni auth logout` removes the stored key

- [#50](https://github.com/omnidotdev/cli/pull/50) [`d11c635`](https://github.com/omnidotdev/cli/commit/d11c635588a55afe5541db898e1c266be329914e) Thanks [@coopbri](https://github.com/coopbri)! - Remove the client-side Aether usage recorder. The CLI no longer reads `AETHER_URL`, `AETHER_APP_ID`, or `AETHER_SERVICE_API_KEY` or posts usage costs: a client never holds a service key, and the Synapse gateway meters and bills AI usage. The status bar and `/cost` now label the session cost as a list-price estimate, not the bill

- [#30](https://github.com/omnidotdev/cli/pull/30) [`ef1cb6a`](https://github.com/omnidotdev/cli/commit/ef1cb6a1132a78070b2d709dde29f41887ec9c7a) Thanks [@coopbri](https://github.com/coopbri)! - Add ecosystem plugin system with three plugin types (bin, api, launch), plugin discovery from config directory and PATH, and CLI routing via external_subcommand

- [#31](https://github.com/omnidotdev/cli/pull/31) [`b7b0321`](https://github.com/omnidotdev/cli/commit/b7b03219915cdb83355b1b8217531c0e6d1cef86) Thanks [@coopbri](https://github.com/coopbri)! - Remove the standalone `omni shell` subcommand in favor of a unified agent interface. Natural language shell tasks are now handled by `omni agent`, which routes simple shell commands through its existing tool system. This aligns with industry best practice (single agentic entry point) and reduces user-facing complexity.

  Breaking change: `omni shell "list files"` is now `omni agent "list files"` (or `omni a "list files"`)

### Patch Changes

- [#47](https://github.com/omnidotdev/cli/pull/47) [`e4c600b`](https://github.com/omnidotdev/cli/commit/e4c600bbe6776e1ff5bc9d91b07c3ad46a9edc17) Thanks [@coopbri](https://github.com/coopbri)! - Update `agent-core` and `llm` to 1.3.8

- [#46](https://github.com/omnidotdev/cli/pull/46) [`0e252d5`](https://github.com/omnidotdev/cli/commit/0e252d5ca9ff6b0b8f9509d76a0f21a6401869b2) Thanks [@coopbri](https://github.com/coopbri)! - Default to `claude-sonnet-5-5` and title sessions with `claude-haiku-5-5`, replacing retired Claude model ids that now fail upstream, and price the current Claude models for usage estimates

- [#53](https://github.com/omnidotdev/cli/pull/53) [`034b06d`](https://github.com/omnidotdev/cli/commit/034b06d9fca5e940c802ad597b50f7e3bc489ea4) Thanks [@coopbri](https://github.com/coopbri)! - Route knowledge retrieval (embeddings and query condensing) through the Synapse gateway when you sign in with a Synapse API key, instead of sending that key to OpenAI. A Synapse key is now only ever sent to your Synapse gateway; an OpenAI key still goes directly to OpenAI. Semantic knowledge search also works when no `openai` provider is configured

- [#54](https://github.com/omnidotdev/cli/pull/54) [`dfa4391`](https://github.com/omnidotdev/cli/commit/dfa4391f30b4b07d6c1912be0e3e691796cfd552) Thanks [@coopbri](https://github.com/coopbri)! - Cost estimates no longer price models their providers have shut down (Claude Opus 4 and 4.1, Claude 3.x, o1, o1-mini, o3-mini, o4-mini, gpt-4-turbo, Gemini 1.5, 2.0, and 2.5) and now price their replacements from the official pricing pages: `gpt-5.6-sol`, `gpt-5.6-terra`, `gemini-3.6-flash`, `gemini-3.8-flash`, `gemini-3.5-flash-lite`, `gemini-3.1-flash-lite`, and `gemini-3.1-pro-preview`

## 0.6.0

### Minor Changes

- [`95fdd7b`](https://github.com/omnidotdev/cli/commit/95fdd7bb404fe65a5578093666a771e7d5569d76) Thanks [@coopbri](https://github.com/coopbri)! - Wire advanced RAG pipeline from agent-core: LLM query condensing, BM25+embedding hybrid search with reciprocal rank fusion, and optional cross-encoder reranking for knowledge retrieval

- [`00c6830`](https://github.com/omnidotdev/cli/commit/00c6830e93a6b6e2128978c06f4e9a3117941636) Thanks [@coopbri](https://github.com/coopbri)! - Add per-turn knowledge selection so relevant knowledge chunks are injected based on each user message instead of only at init, and migrate shared knowledge types to agent-core

## 0.5.0

### Minor Changes

- [`7cf01b9`](https://github.com/omnidotdev/cli/commit/7cf01b9848be160c23d86f9b82d160c3d022c68d) Thanks [@coopbri](https://github.com/coopbri)! - Record AI token usage to Aether for billing after each LLM completion

- [`a94576a`](https://github.com/omnidotdev/cli/commit/a94576a72e195c80f6c5b23d174099fcd405a751) Thanks [@coopbri](https://github.com/coopbri)! - Add `@file` mention expansion to inline file contents as a fenced code block in the prompt

- [`7cf01b9`](https://github.com/omnidotdev/cli/commit/7cf01b9848be160c23d86f9b82d160c3d022c68d) Thanks [@coopbri](https://github.com/coopbri)! - Add `omni auth login` and `omni auth logout` commands for cloud Synapse authentication

- [`a94576a`](https://github.com/omnidotdev/cli/commit/a94576a72e195c80f6c5b23d174099fcd405a751) Thanks [@coopbri](https://github.com/coopbri)! - Add /compact slash command to summarize old messages and free context window space

- [`a94576a`](https://github.com/omnidotdev/cli/commit/a94576a72e195c80f6c5b23d174099fcd405a751) Thanks [@coopbri](https://github.com/coopbri)! - Add /cost slash command to display per-session token usage and estimated cost

- [`7cf01b9`](https://github.com/omnidotdev/cli/commit/7cf01b9848be160c23d86f9b82d160c3d022c68d) Thanks [@coopbri](https://github.com/coopbri)! - Add knowledge pack support with Manifold resolver, local caching, and tag-based chunk selection for persona system prompts

- [`11cd883`](https://github.com/omnidotdev/cli/commit/11cd883b1eff28980921697e70908650d6554daf) Thanks [@coopbri](https://github.com/coopbri)! - Add MCP STDIO reconnect-and-retry on transport failure, and animated braille spinner for tool calls in the TUI (inline block + status bar)

- [`9ece8de`](https://github.com/omnidotdev/cli/commit/9ece8de666d5775a608431f040565a8ca3869619) Thanks [@coopbri](https://github.com/coopbri)! - Add `multi_search` tool for parallel multi-source web search and TUI display for tool call activity

- [`65d45be`](https://github.com/omnidotdev/cli/commit/65d45be37e89c6b79f62d95b9ef9c539ff9accb8) Thanks [@coopbri](https://github.com/coopbri)! - Add Synapse client integration, agent-core provider registry, and Beacon browser tool

- [`a94576a`](https://github.com/omnidotdev/cli/commit/a94576a72e195c80f6c5b23d174099fcd405a751) Thanks [@coopbri](https://github.com/coopbri)! - Add /undo slash command to revert last agent file changes using shadow git snapshots

### Patch Changes

- [`1ddde64`](https://github.com/omnidotdev/cli/commit/1ddde64516fd8b698cbc41ada96b30407b721014) Thanks [@coopbri](https://github.com/coopbri)! - Fix hardcoded Sonnet pricing with model-aware cost lookup, add auth token extraction fallback chain, and add missing tests

## 0.4.0

### Minor Changes

- [`7923c3c`](https://github.com/omnidotdev/cli/commit/7923c3c2ae58e863b5a5964905db57701a610284) Thanks [@coopbri](https://github.com/coopbri)! - Add Kimi 2.5 (Moonshot AI) provider support

  - Add `kimi` provider with OpenAI-compatible API at `api.moonshot.cn`
  - Add models: `kimi-k2.5`, `moonshot-v1-128k`, `moonshot-v1-32k`
  - Add prefix detection for `kimi-*` and `moonshot-*` model names
  - Set `MOONSHOT_API_KEY` environment variable to use

## 0.3.0

### Minor Changes

- [`0783ebd`](https://github.com/omnidotdev/cli/commit/0783ebdfc88814b2c20aa517b2309685d5a7f776) Thanks [@coopbri](https://github.com/coopbri)! - Add unified LLM provider, session sharing, skill system, and LSP integration

  - Add unified LLM provider via `llm` crate supporting Anthropic, OpenAI, Google Gemini, Groq, and Mistral
  - Add session sharing with URL tokens, secrets, and optional TTL expiration
  - Add CLI commands: `omni session share` and `omni session unshare`
  - Add skill system for loading reusable instructions from SKILL.md files
  - Discover skills from `.omni/skill/`, `.opencode/skill/`, and `.claude/skills/` directories
  - Add `skill` tool for agents to load specialized instructions on demand
  - Add LSP integration with support for 13 language servers
  - Add `lsp` tool for code intelligence (hover, definition, references, symbols)
  - Add agent loop detection to prevent infinite tool call loops
  - Add secret masking for API keys, tokens, and credentials in tool output
  - Add MCP server integration to discover and execute external tools
  - Add plugin auto-discovery and integration into agent tool registry

- [`80a07eb`](https://github.com/omnidotdev/cli/commit/80a07ebd733a3c7a30041cb0c16c905698385291) Thanks [@coopbri](https://github.com/coopbri)! - Add GitHub integration tools

  - Add `github_pr` tool for creating pull requests
  - Add `github_issue` tool for creating, viewing, listing, and closing issues
  - Add `github_pr_review` tool for viewing PRs, diffs, checks, and adding comments
  - All tools use the `gh` CLI and respect plan mode restrictions

- [`46bedb3`](https://github.com/omnidotdev/cli/commit/46bedb3837e9f738a089d91a7fb9b335eecdf1ad) Thanks [@coopbri](https://github.com/coopbri)! - Add persistent memory system for cross-session context

  - Add `memory_add` tool for storing facts about user preferences, project patterns, and corrections
  - Add `memory_search` tool for finding relevant memories by query or category
  - Add `memory_delete` tool for removing outdated memories
  - Memories persist across sessions and can be injected into system prompts
  - Support for pinned memories that are always included in context

- [`08b5595`](https://github.com/omnidotdev/cli/commit/08b559543609df28f5341264209da8ccdada43a9) Thanks [@coopbri](https://github.com/coopbri)! - Add sandboxed execution tool

  - Add `sandbox_exec` tool for running untrusted code safely
  - Uses Docker containers with resource limits when available
  - Falls back to timeout + restricted env when Docker not present
  - Supports Python, Node, Ruby, and shell execution
  - Configurable timeout, network access, and workdir mounting

- [`761b54a`](https://github.com/omnidotdev/cli/commit/761b54a9c70079e23756dcea33d22b387c0a00ea) Thanks [@coopbri](https://github.com/coopbri)! - Add session continuity flags for resuming conversations

  - Add `--continue` / `-c` flag to resume most recent session
  - Add `--session` / `-s` flag to resume specific session by ID or slug
  - Works with both `tui` and `agent` commands
  - Session list now shows slugs for easier CLI use
  - Fail fast with clear error for invalid session IDs

- [`6e4f1ac`](https://github.com/omnidotdev/cli/commit/6e4f1ac1f4c38c26ebe5b4a856db60e4b4a7cb2e) Thanks [@coopbri](https://github.com/coopbri)! - Add new agent tools and LLM providers

  - Add `apply_patch` tool for applying unified diffs to files
  - Add `multi_edit` tool for editing multiple files in a single operation
  - Add support for Groq, Google Gemini, Mistral, LMStudio, OpenRouter, and Together AI providers

### Patch Changes

- [`761b54a`](https://github.com/omnidotdev/cli/commit/761b54a9c70079e23756dcea33d22b387c0a00ea) Thanks [@coopbri](https://github.com/coopbri)! - Wrap command palette selection at top/bottom for better UX

## 0.2.1

### Patch Changes

- [`ccaf64f`](https://github.com/omnidotdev/cli/commit/ccaf64f71c0410fefda4b7f1b8a7b084b58cfa69) Thanks [@coopbri](https://github.com/coopbri)! - Improve terminal compatibility and provider configuration UX

  - Fix key event handling for Termux and other terminals that don't report KeyEventKind correctly
  - Show provider-agnostic messages when no provider is configured
  - Update placeholder text to guide users toward configuration

- [`5820f20`](https://github.com/omnidotdev/cli/commit/5820f20c30130331be52342b49884aba782e50ae) Thanks [@coopbri](https://github.com/coopbri)! - Improve TUI experience

  - Fix message cutoff by removing bottom padding and correcting height calculations
  - Show activity status (e.g., "Using Bash...") instead of just "Thinking..."
  - Add vertical and horizontal padding to user messages for better visual separation
  - Lighten user message background color for a "previous message" look
  - Implement smooth line-by-line scrolling for messages
  - Allow typing while agent is responding (can prepare next message)
  - Add rich diff rendering for all tool output (muted green/red for diff-like content)
  - Fix paste behavior: pasted text now inserts without auto-submitting
  - Add Ctrl+Left/Right for word-by-word cursor movement

## 0.2.0

### Minor Changes

- [`04e91f8`](https://github.com/omnidotdev/cli/commit/04e91f8025a6bb48b9e65b2c085ead25b2cd29ec) Thanks [@coopbri](https://github.com/coopbri)! - Add model autocomplete dropdown with automatic provider switching

  - Type `/model ` to see available models with provider info
  - Arrow keys navigate, Tab/Enter to select
  - Automatically switches provider when model requires it (e.g., gpt-4o switches to OpenAI)

- [`7b14e8f`](https://github.com/omnidotdev/cli/commit/7b14e8f141e9c3a0b1596b331fa6ec2fb670c2e5) Thanks [@coopbri](https://github.com/coopbri)! - Add session management to TUI

  - Switch between sessions with Ctrl+S and Enter
  - Create new sessions with 'n' key
  - Delete sessions with 'd' key
  - Session list blocked while streaming

### Patch Changes

- [`770af7a`](https://github.com/omnidotdev/cli/commit/770af7a706a0185d908a6d9a343421bde29c5b03) Thanks [@coopbri](https://github.com/coopbri)! - Fix autoscroll, text wrapping, and model identity

  - Fix autoscroll during streaming responses
  - Fix text wrapping in tool output (was overflowing on long lines)
  - Fix model self-identification when switching models mid-conversation

- [`f87c14d`](https://github.com/omnidotdev/cli/commit/f87c14d355d53441fbc4a6949a786b5051b76642) Thanks [@coopbri](https://github.com/coopbri)! - Make clipboard support optional via `clipboard` feature flag for Termux/Android compatibility

## 0.1.0

### Minor Changes

- [`be9dba9`](https://github.com/omnidotdev/cli/commit/be9dba9b605f72e9e803a0b7cae75cf4ee1381cb) Thanks [@coopbri](https://github.com/coopbri)! - Opening the conduit
