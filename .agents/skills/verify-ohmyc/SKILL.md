---
name: verify-ohmyc
description: Verify OhMyC changes with browser, CLI or native macOS E2E journeys, TLA+ checks for assistant snapshots and read receipts, or Rust tests for Global key display consent. Use for panel lifecycle, T3 Code visits, IME feedback, waveform and bell queues, approvals, settings, registration or timeline sync.
---

# Verify OhMyC

Run from the repository root. Read the playbook named in the request or select it by the behavior under test. Combine playbooks when a change crosses boundaries.

## Playbooks

| Playbook | When to use it | Evidence |
| --- | --- | --- |
| [e2e](playbooks/e2e.md) | Browser connection, agent navigation, themes, dashboard CLI registration and sync, native panel lifecycle, T3 Code visits or Chinese IME feedback | Helper health checks and the relevant journeys in the [feature map](features/README.md) |
| [assistant-snapshots](playbooks/assistant-snapshots.md) | Approval ordering, pushes and polling, React Query, prompt submission, Antigravity btw replies, confirmed jumps, persistence or waveform and bell consistency | Both TLC models, Rust store tests and focused UI tests |
| [global-keys](playbooks/global-keys.md) | Global key display opt-in, assistant settings patches, defaults or environment overrides | Four Rust tests covering consent transitions and stored preferences |

For example, a change to when a waveform click marks a reply read needs `assistant-snapshots` and the native queue journey in `e2e`. A change confined to consent defaults needs only `global-keys`. Each helper's `all` applies only to that helper.

## Local isolation

Never launch Claude, submit prompts or write local Claude transcripts, including simulated JSONL fixtures. Use the selected playbook's scoped commands. Only the GitHub-hosted CLI journey may seed transcripts. Never set CI flags locally to bypass its guard. Stop the affected check if an isolation guard fails.

## Results

Report each selected playbook separately. Include the checks run, failures, missing prerequisites and unverified steps. Keep model results distinct from implementation tests and separate browser, CLI and native evidence. Use the playbook's replay or cleanup instructions before finishing.
