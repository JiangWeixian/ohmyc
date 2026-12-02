# Skill Usage Insights Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Show real skill invocation history through Top 3 usage cards and a directly routable skill detail view with weekly trends and estimated content tokens.

**Architecture:** Add one read-only Rust timeline query and expose it as `timeline.skill_usage` through the existing Tauri transport. Keep Skills-specific components separate from the shared Agents/Commands components; React Query supplies usage maps while the UI fills missing weeks and handles empty/single-point series locally.

**Tech Stack:** Rust + rusqlite + Tauri commands, React 19 + TypeScript + TanStack Query + React Router + Tailwind, Vitest + Testing Library.

**Spec:** `docs/demos/skill-usage-ticker.html` and `DESIGN.md` decision `2026-11-26`.

## Global Constraints

- Desktop transport is `timeline.skill_usage` → Tauri `timeline_skill_usage`; all database work is read-only.
- Counts are **recorded uses**: one row per `(session_id, skill_name)`, not sub-invocation telemetry.
- Detail route is `/explore/skills/:skillName?locatorId=<encoded-id>` so direct links retain source identity.
- Use Ghost ranks `01/02/03`, transparent chart text, no Back button, no metric card, no divider, and no text-background mask.
- `estimatedTokens = ceil(skill.content.length / 4)`; label it as estimated, never exact token telemetry.
- Empty and single-point trends must not throw, fabricate activity, or break route initialization.
- Respect existing theme tokens, responsive layouts, WCAG AA, and `prefers-reduced-motion`; do not alter Agents or Commands.
- Rust checks use the pinned toolchain; final checks include `cargo clippy --all-targets --all-features -- -D warnings`, `pnpm build`, and UI Storybook tests for added stories.

## Review Focus

- Empty/one-point/new-skill trends: render honest empty or horizontal states, with tests in Tasks 2 and 3.
- Duplicate names across sources: preserve `locatorId` in direct links, tested in Task 5.
- HTML-like frontmatter and descriptions: render as text, tested in Task 4.
- Source filtering and zero usage: show a usable empty state and `No recorded activity`, tested in Tasks 2 and 4.
- Keyboard/narrow-screen/reduced-motion use: chart remains operable without pointer movement or animation, tested in Tasks 3 and 6.

---

### Task 1: Read-only skill usage query

**Files:**
- Modify: `crates/ohmyc-core/src/timeline.rs`
- Modify: `crates/ohmyc-core/src/timeline/test_db.rs` only if a helper is required
- Modify: `packages/desktop/src-tauri/src/api/timeline.rs`
- Modify: `packages/desktop/src-tauri/src/main.rs`

**Interfaces:**
- Produces Rust `SkillUsage { name: String, uses: i64, weekly: Vec<SkillUsagePoint> }` and `SkillUsagePoint { week: String, uses: i64 }`.
- Produces Tauri `timeline_skill_usage() -> SkillUsageResponse`, consumed by the UI as `timeline.skill_usage`.
- SQL weeks use ISO `YYYY-Www` (`strftime('%G-W%V', started_at/1000, 'unixepoch', 'localtime')`).

- [ ] **Step 1: Write failing Rust tests**
  - Seed several sessions and skills; assert total counts, descending names, ISO weekly counts, and an empty database returning `[]`.
  - Run `cargo test -p ohmyc-core timeline::tests::skill_usage -- --nocapture`; expect failure because `skill_usage` is undefined.

- [ ] **Step 2: Implement the query and command**
  - Use two grouped queries: total `COUNT(*)` and per-name/per-week `COUNT(*)`, joined to `sessions` for timestamps.
  - Register `timeline_skill_usage` in the Tauri handler.
  - Run the same tests plus `cargo test -p ohmyc-core`; expect all to pass.

- [ ] **Step 3: Commit**
  - `git add crates/ohmyc-core/src/timeline.rs packages/desktop/src-tauri/src/api/timeline.rs packages/desktop/src-tauri/src/main.rs`
  - `git commit -m "feat(timeline): expose skill usage aggregates"`

### Task 2: UI usage types, series normalization, and data hook

**Files:**
- Create: `packages/ui/src/lib/skill-usage.ts`
- Create: `packages/ui/src/hooks/use-skill-usage.ts`
- Create: `packages/ui/src/tests/skill-usage.test.ts`
- Create: `packages/ui/tests/hooks/use-skill-usage.test.tsx`

**Interfaces:**
- `SkillUsagePoint { week: string, uses: number }`
- `SkillUsage { name: string, uses: number, weekly: SkillUsagePoint[] }`
- `useSkillUsage()` returns `SkillUsage[]` from `timeline.skill_usage`.
- `buildUsageSeries(weekly, now)` returns twelve chronological points with zero-filled gaps.
- `formatEstimatedTokens(content)` returns compact strings such as `≈ 2.4K`.

- [ ] **Step 1: Write failing tests**
  - Cover zero-filled weeks, ISO year boundaries, empty input, single-point series, token estimates, and response unwrapping.
  - Run `pnpm --filter @ohmyc/ui test -- --project=unit --run src/tests/skill-usage.test.ts tests/hooks/use-skill-usage.test.tsx`; expect missing-module failures.

- [ ] **Step 2: Implement helpers and hook**
  - Compute ISO Monday/Thursday weeks in UTC, map source counts, and emit the most recent twelve points.
  - Return empty input unchanged; preserve each source point's value and ISO week while zero-filling other weeks.
  - Run the focused tests; expect all to pass.

- [ ] **Step 3: Commit**
  - `git add packages/ui/src/lib/skill-usage.ts packages/ui/src/hooks/use-skill-usage.ts packages/ui/src/tests/skill-usage.test.ts packages/ui/tests/hooks/use-skill-usage.test.tsx`
  - `git commit -m "feat(ui): add skill usage model and query hook"`

### Task 3: Accessible transparent usage chart

**Files:**
- Create: `packages/ui/src/components/skill-usage-chart.tsx`
- Create: `packages/ui/src/stories/design-system/SkillUsageChart.stories.tsx`
- Create: `packages/ui/tests/components/skill-usage-chart.test.tsx`

**Interfaces:**
- `SkillUsageChart({ trend, uses, className? })` consumes normalized points from Task 2.
- Pointer and Left/Right/Home/End scrubbing update the current value; empty input renders `No recorded activity` and is not a slider.

- [ ] **Step 1: Write failing component tests**
  - Assert empty and single-point output, `1 recorded use`, `1,284`, pointer scrub, and keyboard scrub.
  - Run `pnpm --filter @ohmyc/ui test -- --project=unit --run tests/components/skill-usage-chart.test.tsx`; expect missing-component failure.

- [ ] **Step 2: Implement chart and story**
  - SVG line/area remains transparent behind text; one point becomes a horizontal line.
  - Keep text out of any background container and disable nonessential movement under reduced motion.
  - Add normal, single-point, empty, and long-value stories.
  - Run the focused tests; expect all to pass.

- [ ] **Step 3: Commit**
  - `git add packages/ui/src/components/skill-usage-chart.tsx packages/ui/src/stories/design-system/SkillUsageChart.stories.tsx packages/ui/tests/components/skill-usage-chart.test.tsx`
  - `git commit -m "feat(ui): add accessible skill usage chart"`

### Task 4: Top 3 skill list with Ghost ranks

**Files:**
- Create: `packages/ui/src/components/skill-usage-card.tsx`
- Modify: `packages/ui/src/routes/skills-page.tsx`
- Create: `packages/ui/tests/components/skills-page.test.tsx`

**Interfaces:**
- `SkillUsageCard({ skill, usage, rank, onOpen })` displays identity, description, total uses, and Task 3 chart.
- List sorts usage descending and shows at most three items in one desktop row.

- [ ] **Step 1: Write failing list tests**
  - Assert rank order `01/02/03`, one-row class, HTML-like description rendered as text, zero-usage fallback, empty list, and open callback.
  - Run `pnpm --filter @ohmyc/ui test -- --project=unit --run tests/components/skills-page.test.tsx`; expect failures before the new list exists.

- [ ] **Step 2: Implement card and list**
  - Keep chart interaction outside the card-main button.
  - Use existing `EntityCard` only as a visual reference; do not change its shared implementation.
  - Navigate using the Task 5 route helper.
  - Run focused tests; expect all to pass.

- [ ] **Step 3: Commit**
  - `git add packages/ui/src/components/skill-usage-card.tsx packages/ui/src/routes/skills-page.tsx packages/ui/tests/components/skills-page.test.tsx`
  - `git commit -m "feat(skills): rank top three skills by usage"`

### Task 5: Direct skill detail route and right-hand summary

**Files:**
- Create: `packages/ui/src/lib/skill-detail-route.ts`
- Create: `packages/ui/src/routes/skill-detail-page.tsx`
- Modify: `packages/ui/src/app-shell.tsx`
- Create: `packages/ui/tests/components/skill-detail-page.test.tsx`

**Interfaces:**
- `skillDetailPath({ id, locatorId? })` returns `/explore/skills/<name>?locatorId=<encoded>`.
- Detail reads `skillName` plus `locatorId` and uses `useSkill` and `useSkillUsage` without selection state or a Back button.
- Right side: name/description, compact chart, recorded uses, estimated tokens. Left side: Markdown content.

- [ ] **Step 1: Write failing route/detail tests**
  - Assert encoded locator preservation, direct-route rendering, two metrics, missing description, and unknown-skill state.
  - Run `pnpm --filter @ohmyc/ui test -- --project=unit --run tests/components/skill-detail-page.test.tsx`; expect missing-route failures.

- [ ] **Step 2: Implement route and detail**
  - Add `/explore/skills/:skillName` before `/explore/*`; command palette skill search uses the same helper.
  - Reuse `MarkdownRenderer`; do not modify shared `EntityDetail`.
  - Run focused tests and `pnpm --filter @ohmyc/ui test -- --project=unit --run`; expect all to pass.

- [ ] **Step 3: Commit**
  - `git add packages/ui/src/lib/skill-detail-route.ts packages/ui/src/routes/skill-detail-page.tsx packages/ui/src/app-shell.tsx packages/ui/tests/components/skill-detail-page.test.tsx`
  - `git commit -m "feat(skills): add direct usage detail route"`

### Task 6: Design log, release note, and full verification

**Files:**
- Modify: `DESIGN.md`
- Create: `.changeset/skill-usage-insights.md`

**Interfaces:**
- `@ohmyc/desktop: minor` for the new user-facing skill analytics surface.

- [ ] **Step 1: Add release note and run standard checks**
  - Confirm `rustup show active-toolchain`.
  - Run `cargo test --workspace`, `cargo clippy --all-targets --all-features -- -D warnings`, `pnpm test`, `pnpm build`, and `pnpm --filter @ohmyc/ui test:storybook`.
  - Expect every command to exit 0.

- [ ] **Step 2: Verify the real scenario**
  - Launch the desktop UI and inspect the actual Top 3 ordering, Ghost ranks, pointer/keyboard scrub, direct detail URL, empty-usage skill, and narrow viewport.
  - Confirm no text background masks, chart dividers, or metric cards remain.

- [ ] **Step 3: Commit**
  - `git add DESIGN.md .changeset/skill-usage-insights.md`
  - `git commit -m "docs: record skill usage insights design and release"`
