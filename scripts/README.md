# Assistant panel checks

Use [verify-ohmyc](../.agents/skills/verify-ohmyc/SKILL.md) to select the relevant checks. Run the commands below from the repository root.

- [Assistant snapshots and read receipts](../.agents/skills/verify-ohmyc/playbooks/assistant-snapshots.md) · `scripts/check-assistant-model.sh` checks [snapshot ordering](../verification/assistant/AssistantSnapshots.tla) and [read receipts](../verification/assistant/AssistantReceipts.tla) with Java 11+ and checksum-pinned TLA+ tools v1.7.4.
- [Global key display consent](../.agents/skills/verify-ohmyc/playbooks/global-keys.md) · `bash .agents/skills/verify-ohmyc/check-global-keys.sh` checks settings transitions with the pinned Rust toolchain.
- [End-to-end verification](../.agents/skills/verify-ohmyc/playbooks/e2e.md) covers browser, CLI and macOS native journeys with isolated fixtures.

## Assistant implementation

- Both lists use `packages/ui/src/components/assistant/session-actions.ts` for the M shortcut. Check the agent, session ID and clicked turn in `assistant-panel.test.tsx`.
- The five Tauri commands live in `packages/desktop/src-tauri/src/api/assistant.rs`. Under `src/assistant/`, follow `runtime.rs` to `jump/mod.rs` for dispatch and confirmation. An automatic read receipt needs a confirmed jump and the clicked turn ID.
- In that directory, `agents/` handles host-specific behavior, `jump/` handles tmux and Ghostty, and `panel/` owns the native window and geometry.
- In `crates/ohmyc-core/src/assistant/`, keep `mapping.rs` lookups in sync with the spec table. Check locator support and stale receipts in `store.rs`.

Run from the repository root. Use a single Vitest filter so a stale path cannot hide among valid ones.

```sh
pnpm --filter @ohmyc/ui test assistant
node scripts/check-command-map.mjs
rustup show active-toolchain
cargo test --locked -p ohmyc-core --lib assistant::mapping:: -- --skip claude
cargo test --locked -p ohmyc-core --lib assistant::types:: -- --skip claude
cargo test --locked -p ohmyc-core --lib assistant::store:: -- --skip claude
cargo test --locked -p ohmyc-desktop --lib assistant:: -- --skip claude
```

The desktop filter includes `api::assistant::tests` and the panel, jump and agent modules. These local checks skip Claude cases and leave live integration tests ignored.

Check the UI run includes all four files under `packages/ui/tests/`.

- `components/assistant/assistant-panel.test.tsx`
- `components/assistant/key-display.test.tsx`
- `components/settings/assistant-panel-switch.test.tsx`
- `hooks/use-assistant.test.tsx`

Timeline v1 frames from older plugins omit `replyPreview`. Session cards fall back to status. Newer hooks can include a preview on a replied turn. Both cases have fixtures in `crates/ohmyc-core/src/assistant/fixtures/`.

For a native macOS check, open two sessions in one project. Finish the second one first and click its alert. Verify the second session ID or original pane is active. Bringing the app forward alone does not confirm the jump.
