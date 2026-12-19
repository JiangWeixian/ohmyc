# Assistant panel checks

Run from the repository root. Use a single Vitest filter so a stale path cannot hide among valid ones.

```sh
pnpm --filter @ohmyc/ui test assistant
node scripts/check-command-map.mjs
rustup show active-toolchain
cargo test --locked -p ohmyc-core --lib assistant::types::tests
cargo test --locked -p ohmyc-desktop --lib assistant::
```

Check the UI run includes all four files under `packages/ui/tests/`.

- `components/assistant/assistant-panel.test.tsx`
- `components/assistant/key-display.test.tsx`
- `components/settings/assistant-panel-switch.test.tsx`
- `hooks/use-assistant.test.tsx`

Timeline v1 frames from older plugins omit `replyPreview`. Session cards fall back to status. Newer hooks can include a preview on a replied turn. Both cases have fixtures in `crates/ohmyc-core/src/assistant/fixtures/`.

For a native macOS check, open two sessions in one project. Finish the second one first and click its alert. Verify the second session ID or original pane is active. Bringing the app forward alone does not confirm the jump.
