---
"@ohmyc/desktop": minor
---

Add CC Host quota support for Claude Code. When the active Anthropic endpoint is cchost.ai, OhMyC uses CC Host's documented `/v1/usage` API to show Claude quota windows and reset times while preserving the existing OAuth fallback for official Claude accounts.
