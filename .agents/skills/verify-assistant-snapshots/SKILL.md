---
name: verify-assistant-snapshots
description: Check assistant snapshot ordering after changes to Rust capture, approval resolution, Tauri pushes, polling or React Query cache updates.
---

# Verify assistant snapshots

A delayed notification must never bring a resolved approval back to the panel. An incorrect row can send the user back to a finished interaction.

Run from the repository root with Java 11 or newer and the workspace dependencies installed.

```sh
scripts/check-assistant-model.sh
pnpm --filter @ohmyc/ui exec vitest run --project unit tests/hooks/use-assistant.test.tsx
```

The script fetches the checksum-pinned TLA+ tools v1.7.4 on first use. Set TLA2TOOLS to a local copy for offline use. Read every model result with /statechart. Use the shortest path to replay a failure through the hook before changing the model. A missing check or a nonzero exit requires investigation.

## Coverage

The integration was verified on the changes based on d9bb81f941a6280d1970a612a1513c31e0990623. Compare these paths with the revision introducing this skill before relying on the result.

- In verification/assistant/AssistantSnapshots.tla, Resolve matches the ApprovalResolved branch in crates/ohmyc-core/src/assistant/store.rs.
- Capture matches Running.snapshot in packages/desktop/src-tauri/src/assistant/runtime.rs. The store mutex covers both snapshot creation and revision allocation. Each watcher, resolver or poll can deliver later.
- Deliver matches useAssistant in packages/ui/src/hooks/use-assistant.ts. Both setQueryData and query results compare revisions when committing to the cache.
- packages/ui/tests/hooks/use-assistant.test.tsx exercises both delivery paths using deferred reads and stub Tauri events.

The model has one panel, one approval, one resolution, a watcher push, a resolver push and a poll. All three snapshots can arrive out of capture order. NewestDelivered checks the highest delivered revision. NoResurrection keeps a cleared approval cleared. Converged requires an empty queue of deliveries to leave the resolved state visible once all captures are complete. This bound omits dropped events, repeated requests, restarts, failures and scheduling fairness.

TLC reached 64 distinct states. In a scratch copy, replace the Deliver comparison with unconditional assignment of msg. The three rules should fail in 4, 5 and 7 steps respectively. In a scratch UI copy, returning the incoming snapshot unconditionally should fail the delayed watcher and delayed read regressions. Restore both and confirm green checks. When the protocol changes, update the model, replay tests and sync reference together. Use /maintain-formal-verification-skill for later resynchronization.
