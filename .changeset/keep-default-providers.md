---
"@omnidotdev/cli": patch
---

Adding a provider under `[agent.providers]` in your config no longer hides the built-in providers: your entries now add to them or override the ones with the same name.
