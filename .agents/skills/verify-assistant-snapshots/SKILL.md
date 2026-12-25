---
name: verify-assistant-snapshots
description: Check assistant snapshot ordering and read receipts after changes to approvals, pushes, polling, React Query, prompt submission, Antigravity btw turns, jumps, persistence, or the panel, waveform and bell queues.
---

# Verify assistant snapshots and read receipts

A delayed snapshot can bring back an approval. A misplaced read can hide a reply in another conversation. Check both protocols when changing the assistant.

## Run

Run from the repository root with Java 11 or newer, the pinned Rust toolchain and workspace dependencies installed.

```sh
scripts/check-assistant-model.sh
rustup show active-toolchain
cargo test -p ohmyc-core --lib assistant::store::tests
pnpm --filter @ohmyc/ui exec vitest run --project unit tests/hooks/use-assistant.test.tsx tests/components/assistant/assistant-panel.test.tsx
```

Confirm the active compiler matches `rust-toolchain.toml` before running Cargo. The filtered tests use in-memory events and mocked desktop calls. Do not launch a provider, send prompts or create local Claude JSONL fixtures.

The Rust CI job `assistant-model` uses the same shell script. It fetches checksum-pinned TLA+ tools v1.7.4 on first use. Set `TLA2TOOLS` to a local copy for offline use. Expect both modules under `verification/assistant/` to finish with no errors and no states left on the queue. Treat a missing module, skipped rule or nonzero exit as incomplete verification.

Read every model result with /statechart using the matching module and config in a scratch directory. Inspect the rules in the report even when the graph exceeds the chart budget. TLC explores finite models. The Rust and UI tests check corresponding behavior in the implementation.

## Coverage at 876a47b57bfd01e9c1431bb45fa196bda9816891

Both models were checked against this product commit. Compare the paths below with it before relying on the results. Include any new writers of the same state.

### AssistantSnapshots

- `Resolve` models `AssistantStore::apply_from_client` handling `ApprovalResolved` in `crates/ohmyc-core/src/assistant/store.rs`.
- `Capture` models `Running::snapshot` in `packages/desktop/src-tauri/src/assistant/runtime.rs`. The store mutex covers snapshot creation and revision allocation together.
- `Deliver` models `useAssistant` in `packages/ui/src/hooks/use-assistant.ts`. React Query compares revisions at cache commit for both pushed and fetched snapshots.

One approval is resolved once. One watcher push, one resolver push and one poll can arrive out of capture order. The variable `unread` tracks sources awaiting capture. `NewestDelivered` requires the highest delivered revision. `NoResurrection` keeps a cleared approval cleared. `Converged` requires the resolved state once all captures and deliveries finish. This model reached 64 distinct states. It excludes dropped events, repeated requests, restarts and scheduling fairness.

### AssistantReceipts

- In the same store, `Turn` models `apply_turn` and `side_key`. Only an accepted Antigravity start can implicitly acknowledge that conversation's previous reply. A finish can arrive without a start. Rejected events leave the state unchanged and are omitted.
- `Submit` models the Codex and Claude `PromptSubmitted` branch of `apply_from_client`. `TurnState::acknowledged_by` requires a different ID and submission strictly after both start and finish. A queued prompt or same-turn replay must leave the receipt alone. Submission alone starts no work.
- `Mark`, `Open` and `Confirm` map to `mark_viewed`, `advance_viewed` and the runtime's `open_session`. A confirmed jump uses the clicked ID even if a newer reply arrived. A superseded side ID is no longer addressable.
- `Stop` and `Restart` model a successful final `Running::persist` and startup with `restore_viewed`. See `save_at` and `load_at` in `crates/ohmyc-core/src/assistant/persist.rs`. Only receipts survive. Host events can replay into the fresh store.
- `Panel`, `Status` and `Concurrent` project `AssistantStore::status` and `snapshot`. The task and bell filters and `open` in `packages/ui/src/components/assistant/assistant-panel.tsx` consume that same snapshot.

`NoFalseRead` and `NoLostRead` compare the stored receipt prefixes with an independent set of authorized reads. Wrong-conversation writes, stale confirmations and rollback across restart must fail. `SurfaceAgreement` checks that approvals mask replies, the newest eligible reply feeds the bell, and the waveform retains work, approvals and unread replies. `ConcurrentWork` keeps the working indicator active alongside a reply and prevents a waveform jump from consuming that reply.

The model reached 2,080 distinct states. It covers one open parent, either a hook client or Antigravity with one btw conversation, two ordered turns per conversation, one approval flag and one outstanding jump. A manual read can race the jump. Starts occur at 10 and 20, with main finishes two ticks later and side finishes three ticks later. Hook times straddle each boundary. Finished outcomes share the same attention behavior.

The model assumes distinct finish times, non-overlapping turns within a conversation, work evidenced by a running turn and a quiescent successful final save. It excludes plugin parsing and delivery, external busy signals, T3 Code discovery, ID eviction, the 500-receipt limit, disk failures, concurrent saves, crashes and UI delivery order. The two models run separately.

## Replay and maintain

Replay the shortest failing path against the store tests and the two UI tests above. Compare event order, clicked ID, conversation key, timestamps and cache revision. If the code cannot take a step, correct the model and explain the mismatch. If it can, report the sequence and user impact as a product bug. Keep the invariant intact unless the intended behavior changed and tests or documentation establish the new promise.

Check sensitivity in disposable copies, one change at a time.

- Assign `msg` unconditionally in `Deliver`. The three snapshot rules fail in 4, 5 and 7 steps respectively. Returning `next` unconditionally in the real hook breaks the delayed read and watcher tests.
- Remove the finish-time guard from `AcknowledgedBy` or route a btw follow-up to main in `Turn`. Both break `NoFalseRead` in two steps. Removing the same time guard in Rust fails `submitting_acknowledges_only_a_prior_finished_turn_without_starting_work`.
- Replace the maximum in `Advance` with unconditional assignment. A delayed confirmation breaks `NoLostRead` in five steps. Saving zero receipts at shutdown breaks it in four.
- Drop `Bell` from `Waveform` to break `SurfaceAgreement` in one step. Removing `s.unreadTurnId` from the UI task filter fails the unread queue test. Set `TaskTarget` to `Panel` unconditionally to break `ConcurrentWork` in two steps.

Discard the copies and rerun the clean checks. Use /maintain-formal-verification-skill to resynchronize after protocol changes. Update the relevant model, replay tests and bounds together. Advance the sync commit only after checking the correspondence and rerunning both models and the focused tests successfully.
