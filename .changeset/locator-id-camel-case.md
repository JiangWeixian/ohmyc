---
"@ohmyc/shared": patch
"@ohmyc/ui": patch
"@ohmyc/desktop": patch
---

Use Tauri's camelCase `locatorId` argument for detail queries, so duplicate component names open the selected entity rather than the first match.
