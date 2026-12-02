# Antigravity Quota Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add opt-in Antigravity quota monitoring using only the official `agy` JSON usage report.

**Architecture:** A focused provider invokes the official CLI through the existing bounded subprocess helper, maps quota groups into the shared snapshot model, and caches each result for 15 minutes. Existing registry, settings, Quota page, and Menubar surfaces render the new provider; no OAuth or internal HTTP path is introduced.

**Tech Stack:** Rust, serde_json, existing `ohmyc-core` quota registry, TypeScript/React, Vitest, Storybook.

**Spec:** `docs/superpowers/specs/2026-11-30-antigravity-quota-design.md`

## Global Constraints

- Only `agy -p /usage --output-format json` with `AGY_CLI_DISABLE_AUTO_UPDATE=true` and nonfunctional `BROWSER`.
- Require `agy >= 1.1.11`; 3-second version timeout, 90-second usage timeout, existing 64 KiB stdout cap.
- `ANTIGRAVITY_CLI_PATH` is authoritative; never fall through when it is explicitly invalid.
- Antigravity defaults off; cache each result by executable path for 900 seconds.
- No raw stderr, OAuth files, model prompts, internal APIs, or fabricated percentages.

## Review Focus

- Snake_case and camelCase payloads map to the same known windows.
- Missing remaining fractions render unknown, not zero or 100%.
- Old/unknown CLI versions never invoke the usage command.
- Repeated fetches inside 900 seconds invoke the CLI only once; path changes invalidate that cache.
- Antigravity family windows remain visible in Menubar and pressure calculations without admitting other providers' model-specific windows.

---

### Task 1: CLI runner and Antigravity parser

**Files:**
- Create: `crates/ohmyc-core/src/quota/providers/antigravity.rs`
- Create: `crates/ohmyc-core/src/quota/fixtures/antigravity_usage.json`
- Modify: `crates/ohmyc-core/src/quota/credentials.rs`
- Modify: `crates/ohmyc-core/src/quota/providers/mod.rs`

**Interfaces:**
- Consumes: existing `run_with_timeout`, `find_on_path`, `UsageSnapshot`, `UsageWindow`, `SnapshotStatus`.
- Produces: `AntigravityQuota::new().fetch() -> UsageSnapshot`; `parse_response(&str) -> Result<UsageSnapshot, String>`; 900-second process-local caching.

- [ ] **Step 1: Write failing fixture and fake-CLI tests**

Cover both response field styles, remaining-fraction conversion, reset parsing, unknown fractions, old versions, invalid overrides, correct arguments/environment, and one invocation across two fetches inside 900 seconds.

- [ ] **Step 2: Run the tests to verify failure**

Run: `cargo test -p ohmyc-core antigravity`
Expected: FAIL because the provider and resolver do not exist.

- [ ] **Step 3: Implement the resolver, bounded CLI runner, parser, and cache**

Use a fake-CLI-compatible `ANTIGRAVITY_CLI_PATH`; temporary working directory; version and usage commands exactly as specified. Keep raw stderr and credentials out of diagnostics.

- [ ] **Step 4: Run the tests to verify passes**

Run: `cargo test -p ohmyc-core antigravity`
Expected: all Antigravity tests PASS.

### Task 2: Registry, opt-in settings, and UI family rendering

**Files:**
- Modify: `crates/ohmyc-core/src/quota/types.rs`
- Modify: `crates/ohmyc-core/src/quota/mod.rs`
- Modify: `crates/ohmyc-core/src/settings.rs`
- Modify: `packages/ui/src/hooks/use-quota.ts`
- Modify: `packages/ui/src/components/quota/format.ts`
- Modify: `packages/ui/src/components/menubar/quota-section.tsx`
- Modify: `packages/ui/src/components/settings/provider-glyph.tsx`
- Modify: `packages/ui/src/lib/mock-settings.ts`
- Modify: `packages/ui/src/stories/fixtures/quota.ts`
- Modify: provider tests in Rust and TypeScript
- Modify: `DESIGN.md`

**Interfaces:**
- Consumes: `AntigravityQuota::fetch` and its family windows from Task 1.
- Produces: `QuotaProvider::Antigravity` serialized as `antigravity`, default-off Settings state, `G5`/`GW`/`C5`/`CW` Menubar tags.

- [ ] **Step 1: Add failing registry/settings/UI tests**

Expect nine ordered snapshots, Antigravity disabled by default, TypeScript provider metadata, family rows in Menubar, and pressure aggregation limited to Antigravity family windows.

- [ ] **Step 2: Run focused tests to verify failure**

Run: `cargo test -p ohmyc-core quota::` and `pnpm --filter @ohmyc/ui exec vitest --project=unit --run tests/components/menubar/quota-section.test.tsx src/tests/quota/format.test.ts`
Expected: FAIL because the new provider is absent.

- [ ] **Step 3: Record the design decision, then implement the contract**

Update `DESIGN.md` before UI code. Add the enum/registry/settings mappings, TypeScript metadata/default/glyph/fixture, and Antigravity-only Menubar inclusion/tag rules.

- [ ] **Step 4: Run focused tests to verify passes**

Run the commands from Step 2.
Expected: all focused tests PASS.

### Task 3: Release note and verification

**Files:**
- Create: `.changeset/antigravity-quota.md`

**Interfaces:**
- Consumes: the completed provider from Tasks 1–2.

- [ ] **Step 1: Add the release note**

Use the changeset skill and mark `@ohmyc/desktop` minor; no UI package bump is needed solely for the additive provider contract.

- [ ] **Step 2: Run the full automated gates**

Run: `cargo test --workspace`, `cargo clippy --all-targets --all-features -- -D warnings`, `pnpm test`, `pnpm --filter @ohmyc/ui test:storybook`, `pnpm build`, `pnpm changeset status`, and `git diff --check`.
Expected: all PASS with no new warnings.

- [ ] **Step 3: Perform a real read-only check when available**

Resolve the user's actual `agy` path, verify `agy --version`, and make one opted-in official usage request with updater and browser launch disabled. Print only status/window counts, never credentials or account details. If no executable is available, record live verification as not performed.
