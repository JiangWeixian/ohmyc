# Design System — OhMyC

## Product Context
- **What this is:** Personal Coding Monitor with a WebUI for seeing AI-assisted coding activity, momentum, and local agent resources in one profile-like surface.
- **Who it's for:** Developers using Claude Code and related coding agents who want a memorable personal monitor for their own work patterns.
- **Space/industry:** Developer tools / personal AI coding analytics
- **Project type:** Web app (dark-themed dashboard)

## Aesthetic Direction
- **Direction:** Themeable dark — five personalities on a shared dark foundation
- **Decoration level:** Minimal in calm intensity; theme-specific in expressive intensity (scanlines, glow, notched panels, chromatic shadows — all gated and reduced-motion-safe)
- **Mood:** Serious personal monitor whose personality the user chooses. Dense but readable, with one memorable AI-native identity surface.
- **Reference:** Monitor theme → monochrome Linear + GitHub contribution graph; Phosphor Mono → late-night terminal; Amber CRT → IBM 3270; Retro Wave → 80s synthwave arcade; Cyberpunk → CP2077 HUD. All five share the dark foundation; React Bits interaction craft applies throughout.

## Philosophy
Darkness is the native medium. Content emerges from near-black backgrounds through carefully calibrated luminance steps. The Monitor theme uses zero chromatic color — the only "color" is the gradation from white to black. The other four themes introduce themed accent hues, but always on the same dark foundation.

Personality is expressed through themable color, typography, and decoration layers — never through structural redesign. Switching a theme swaps CSS variable values; it does not re-layout the page. The product should be remembered as a **personal Coding Monitor** that the user has made their own, not a generic configuration manager.

## App Logo

- Use the approved paper-clay computer: warm ivory casing, charcoal screen, a single warm-white terminal cursor, and a graphite background.
- The square source is `packages/desktop/src-tauri/icons/mac-computer-app-icon.png`. Preserve its bottom crop, matte texture, and opaque background when generating platform sizes.
- Desktop bundles use the `mac-computer-*` PNG, ICNS, and ICO assets listed in `tauri.conf.json`. Both README files use the same 256px PNG.

## Typography
- **Per-theme font stacks:** Each theme provides `--font-display`, `--font-body`, `--font-mono`:
  - **Monitor:** Inter Variable (display + body), Berkeley Mono (mono)
  - **Phosphor Mono:** JetBrains Mono (display + mono), Inter (body)
  - **Amber CRT:** VT323 (display), IBM Plex Mono (body + mono)
  - **Retro Wave:** Press Start 2P (display), JetBrains Mono (body + mono), Silkscreen for arcade labels, controls, and heatmap microcopy
  - **Cyberpunk:** Chakra Petch (display), Rajdhani (body), Share Tech Mono (mono)
- **OpenType:** `"cv01", "ss03"` enabled globally on Inter-based themes
- **Fonts are self-hosted** via `@fontsource` packages for offline Tauri support
- **Weights:**
  - 400: Reading/body
  - 510: Emphasis/UI (signature weight — between regular and medium)
  - 590: Strong emphasis
  - 300: De-emphasized only
- **Scale:**
  - Hero/Display: 48px / weight 510 / letter-spacing -0.8px / line-height 1.0
  - H1: 32px / weight 400 / letter-spacing -0.5px / line-height 1.13
  - H2: 24px / weight 400 / letter-spacing -0.2px / line-height 1.33
  - H3: 20px / weight 590 / letter-spacing -0.15px / line-height 1.33
  - Body Large: 18px / weight 400 / letter-spacing -0.1px / line-height 1.60
  - Body: 16px / weight 400 / letter-spacing normal / line-height 1.50
  - Small: 15px / weight 400 / letter-spacing -0.1px / line-height 1.60
  - Caption: 13px / weight 510 / letter-spacing -0.05px / line-height 1.50
  - Label: 12px / weight 510 / letter-spacing normal / line-height 1.40
  - Micro: 11px / weight 510 / letter-spacing normal / line-height 1.40

## Color
- **Approach:** Per-theme color systems. The semantic token names (below) do not change across themes; only their values do. The Monitor theme is pure monochrome; Amber is single-hue; Retro and Cyberpunk are multi-hue. See the Theme System section for per-theme color tables.
- **Token contract (all themes must define these):**
  - Backgrounds: `--bg-deep`, `--bg-marketing`, `--bg-panel`, `--bg-surface`, `--bg-hover`
  - Text: `--text-primary`, `--text-secondary`, `--text-tertiary`, `--text-quaternary`
  - Accents: `--accent-primary`, `--accent-secondary`, `--accent-signal`, `--accent-glow`
  - Borders: `--border-subtle`, `--border-standard`, `--border-primary`, `--border-accent`
  - Heatmap: `--heat-0` through `--heat-4`, plus component tokens for graph panel, month/day labels, legend text, and high-intensity glow
- Values below are the Monitor theme. Other themes redefine these tokens in the Theme System section.
- **Backgrounds:**
  - Marketing/Deep: `#08090a` — page background
  - Panel: `#0f1011` — navigation island, panels
  - Surface: `#191a1b` — elevated cards, dropdowns
  - Secondary: `#28282c` — hover states, lightest dark
- **Text:**
  - Primary: `#f7f8f8` — headings, primary content
  - Secondary: `#d0d6e0` — body text, descriptions
  - Tertiary: `#8a8f98` — placeholders, metadata
  - Quaternary: `#62666d` — timestamps, disabled
- **Borders:**
  - Subtle: `rgba(255,255,255,0.05)` — default
  - Standard: `rgba(255,255,255,0.08)` — cards, inputs
  - Primary solid: `#23252a` — prominent separations
  - Secondary solid: `#34343a`
  - Tertiary solid: `#3e3e44`
- **Buttons:**
  - Primary: `#f7f8f8` bg, `#08090a` text (inverted)
  - Ghost: `rgba(255,255,255,0.02)` bg, `#d0d6e0` text, `rgba(255,255,255,0.08)` border
  - Subtle: `rgba(255,255,255,0.04)` bg
- **Semantic (grayscale only):**
  - Success: `rgba(255,255,255,0.7)` — completed states
  - Active: `#f7f8f8` — active/selected
  - Muted: `#62666d` — disabled/inactive
- **Dark mode:** All five app themes use a dark foundation. Only the optional key display below Mini follows the system appearance.

## Spacing (TailwindCSS)
- **Base unit:** 4px
- **Density:** Comfortable with breathing room
- **Scale:**
  - `space-1`: 4px (xs)
  - `space-2`: 8px (sm)
  - `space-3`: 12px (md)
  - `space-4`: 16px (lg)
  - `space-5`: 20px (xl)
  - `space-6`: 24px (2xl)
  - `space-8`: 32px (3xl)
  - `space-10`: 40px (4xl)
  - `space-12`: 48px (5xl)
  - `space-16`: 64px (6xl)
  - `space-20`: 80px (7xl)
  - `space-24`: 96px (8xl)

## Layout
- **Approach:** Grid-disciplined
- **Grid:** 12-column on desktop, 6 on tablet, 1 on mobile
- **Max content width:** 1200px (max-w-6xl)
- **Section padding:** 80px–100px vertical
- **Border radius:**
  - `rounded-sm`: 2px — badges, toolbar buttons
  - `rounded-md`: 6px — buttons, inputs
  - `rounded-lg`: 8px — cards, dropdowns
  - `rounded-xl`: 12px — large panels, major surfaces
  - `rounded-full`: 9999px — pills, chips

## Depth & Elevation
On dark surfaces, elevation is communicated through background luminance steps, not shadows:
- **Level 0 (Flat):** No shadow, `#08090a` bg
- **Level 1 (Surface):** `rgba(255,255,255,0.02)` bg + `rgba(255,255,255,0.08)` border
- **Level 2 (Elevated):** `rgba(255,255,255,0.04)` bg + `rgba(255,255,255,0.08)` border
- **Level 3 (Panel):** `#191a1b` bg + `rgba(255,255,255,0.08)` border
- **Level 4 (Dialog):** `#191a1b` bg + multi-layer shadow stack

## Motion
- **Approach:** Minimal-functional by default; intentional monitor motion for identity surfaces
- **Easing:**
  - Enter: ease-out (150ms)
  - Exit: ease-in (200ms)
  - Move: ease-in-out (200ms)
- **Duration:**
  - Micro: 100ms — focus rings
  - Short: 150ms — hover states
  - Medium: 200ms — page transitions
  - Long: 300ms — modals
- **Reusable motion tokens:** use `--motion-ease-out: cubic-bezier(0.23, 1, 0.32, 1)` for entering/exiting UI, `--motion-ease-in-out: cubic-bezier(0.77, 0, 0.175, 1)` for on-screen movement, `--motion-fast: 120ms`, `--motion-short: 160ms`, and `--motion-medium: 200ms`.
- **Do not use `transition-all` for reusable UI primitives.** Specify exact properties: `color`, `background-color`, `border-color`, `opacity`, and `transform`. Avoid animating `box-shadow`, `width`, `height`, `padding`, `margin`, `top`, or `left`.
- **Command palette open/close is instant or opacity-only.** `⌘K` / Ctrl+K is a high-frequency keyboard surface; it must not scale, slide, blur, or wait behind dialog choreography.
- **Reduced motion removes transform, slide, blur, count-up, parallax, and smooth-scroll movement.** Keep opacity/color transitions only when they help comprehension.
- **Framer Motion scope:** `framer-motion` is allowed for DOM/UI state transitions: navigation island expand/collapse, command palette and dialog entrance, route opacity handoff, entity detail open/close, and DOM count-up numbers when stats render outside Canvas. Do not use Framer for WebGL scene physics.
- **Navigation island motion:** expanded/collapsed state uses a shared-layout morph over 180-220ms with opacity and a bounded blur/focus pull. Expanded content may fade/slide in by 4-6px after the shell begins moving. The collapsed icon badge can use a subtle hover/focus fade or scale up to `1.02`; avoid bounce, springy overshoot, list choreography, or a collapsed mini rail. Reduced motion disables the slide/blur and keeps the state change immediate.
- **No broad layout choreography:** existing Timeline/Library internals should not animate lists, heatmap cells, card grids, or route layout as decoration. State changes stay instant or short-fade for clarity.
- **React Bits / WebGL exception:** The Monitor page may use a single interactive 3D object or shader-like background layer when it reinforces personal identity. R3F/Drei owns Lanyard motion, 3D text, particles, orbital traces, bloom/depth effects, and in-Canvas numeric animation. Keep the rest of the chrome calm, monochrome, and data-first.
- **Reduced motion:** honor `prefers-reduced-motion`; disable count-up, parallax, particles, and nonessential transitions.
- **Per-theme decoration in expressive mode:** Each theme defines a decoration stack that activates only under `[data-intensity="expressive"]`:
  - **Phosphor Mono:** scanline overlay, vignette, phosphor text-glow, blinking cursor.
  - **Amber CRT:** amber scanlines, CRT flicker (≤3 Hz), vignette, amber text-glow.
  - **Retro Wave:** chromatic-offset title shadows (magenta + cyan), neon glow, top-edge gradient stripes on cards.
  - **Cyberpunk:** grid backdrop, notched panel corners (clip-path), hazard-stripe sidebar header, yellow text-glow.
  - **Monitor:** none — Monitor has no expressive decoration; it is calm by definition.
- **Calm intensity disables all of the above** via a single `[data-intensity="calm"]` override block that zeroes every decoration variable. `prefers-reduced-motion: reduce` triggers the same override regardless of the user's intensity choice.
- **Decoration utilities** (`.deco-scanlines`, `.deco-glow-text`, `.deco-notch`, `.deco-vignette`) are registered as Tailwind utilities via a plugin and consume theme CSS variables, so they collapse automatically under calm/reduced-motion without conditional classNames.

## Theme System

The theme system is the source of truth for how the five personalities are implemented. The architecture is CSS-variable-driven with `[data-theme]` and `[data-intensity]` attributes on `<html>`.

### Semantic Token Vocabulary (the contract)
Every theme must provide values for: backgrounds (`--bg-deep/marketing/panel/surface/hover`), text (`--text-primary/secondary/tertiary/quaternary`), accents (`--accent-primary/secondary/signal/glow`), fonts (`--font-display/body/mono`), borders (`--border-subtle/standard/primary/accent`), Timeline page chrome (`--timeline-*` title, lede, controls, select, and stats tokens), heatmap (`--heat-0`–`--heat-4`, `--heat-glow-2`–`--heat-glow-4`, `--heatmap-panel-bg`, `--heatmap-panel-border`, `--heatmap-panel-radius`, `--heatmap-panel-shadow`, `--heatmap-panel-clip`, month/day/legend typography tokens, `--heatmap-cell-radius`, `--heatmap-cell-clip`, `--heatmap-corner-size`, `--heatmap-corner-a-color`, `--heatmap-corner-b-color`, `--heatmap-corner-a-shadow`, `--heatmap-corner-b-shadow`), Menubar popover chrome (`--menubar-*` popover, title, chart, KPI, label, footer, and open-link tokens), and decoration (`--scanline-color/opacity`, `--vignette-strength`, `--title-shadow`, `--text-glow`, `--card-clip`, `--panel-notch-size`). Motion tokens (`--motion-*`) are shared across all themes and do not vary.

A new theme works with zero component code changes as long as it provides values for every token above.

### Theme Registry
| ID | Name | Display font | Swatch |
|---|---|---|---|
| `monitor` | Monitor | Inter | `#f7f8f8` |
| `phosphor` | Phosphor Mono (default) | JetBrains Mono | `#f7f8f8` |
| `amber` | Amber CRT | VT323 | `#ffb000` |
| `retro` | Retro Wave | Press Start 2P | `#00f0ff` |
| `cyberpunk` | Cyberpunk | Chakra Petch | `#fcee0a` |

### Switching
Themes and intensity are switched via the ⌘K command palette or the Settings page (`/explore/settings`, Appearance section) — no additional persistent chrome beyond that route. A custom React `ThemeProvider` mounts `data-theme` and `data-intensity` on `<html>`. On desktop the settings file (`~/.config/ohmyc/settings.json`) is the source of truth; legacy `localStorage['ohmyc-theme']` values migrate once, per field, and web/no-backend mode keeps using localStorage. Theme switches are pure CSS variable swaps (instant); `setTheme` awaits font loading before flipping the attribute. `OHMYC_THEME` / `OHMYC_THEME_INTENSITY` env vars override UI choices and are labeled as such.

### Fonts
Fonts are self-hosted via `@fontsource` packages and dynamically imported per theme (Vite code-splits them). The default theme's fonts preload with the main bundle; the other four load on first switch then cache. Berkeley Mono (Monitor theme, commercial) is declared via a local `@font-face` and shipped under `packages/ui/public/fonts/`.

### Per-theme color tables
Refer to `assets/pixel-variants-20260622/variant-{a,b,c,d}-*.html` `:root` blocks for the authoritative per-theme color values. The implementation ports those values into `[data-theme="…"]` blocks in `globals.css`.

## Component Specs

### Card
- Padding: `p-7` (28px)
- Border: `1px solid rgba(255,255,255,0.08)`
- Border-radius: `rounded-lg` (8px)
- Background: `rgba(255,255,255,0.02)`
- Hover:
  - Background: `rgba(255,255,255,0.04)`
  - Border: `rgba(255,255,255,0.12)`
  - Transition: `background-color, border-color 160ms var(--motion-ease-out)`
- Icon box:
  - Size: `w-10 h-10` (40px)
  - Border-radius: `rounded-lg` (10px)
  - Background: `#f7f8f8` or `#d0d6e0` (inverted text)

### Navigation Island
- **Shell:** floating, borderless island on the left edge. No panel background, no border, no backdrop-filter. Nav items float directly on the page; the page blur creates visual separation when expanded.
- **Interaction:** hover-to-expand. Mouse enter triggers expansion; mouse leave collapses. Touch devices: tap keycap to toggle. Keyboard: focus to expand, blur to collapse.
- **Collapsed state:** 56px wide. First-letter keycaps (M T A S C P) in `var(--font-mono)` 14px. Active item has a 3px phosphor dot on the left edge.
- **Expanded state:** 220px wide. Full nav with icons, grouped Signal (Monitor, Timeline) and Explore (Agents, Commands, Skills, Plugins). Command palette trigger at bottom.
- **Stage Manager effect:** on hover, island rotates `rotateY(18deg)` with `transform-origin: left center`. Page content blurs (`blur(8px)`), dims (`brightness(0.5)`), scales down (`scale(0.96)`). A `rgba(0,0,0,0.3)` dim overlay sits between island and content. All effects animate 420ms ease-out.
- **State management:** zustand store holds `isHovered` (boolean, discrete) + `hoverProgress` (Framer Motion `MotionValue<number>`, continuous 0→1). `setHovered` updates both. `useTransform` derives all visual values from `hoverProgress` without React re-renders.
- **Reduced motion:** disables rotation, blur, scale. Only opacity crossfade remains.
- **No chevron button** — hover-to-expand eliminates manual collapse.

### Header
The standard top header is retired. Do not render a global 64px header on Monitor, Timeline, Agents, Commands, Skills, or Plugins.

- Command palette remains available through `⌘K` / Ctrl+K and may also appear as a compact island action.
- Route-specific controls live in the page body near the content they affect.
- Source filtering, when needed, moves into the relevant page's controls instead of occupying persistent chrome.

### Button
- **Primary:**
  - Background: `#f7f8f8`
  - Text: `#08090a`
  - Padding: `10px 20px`
  - Border-radius: `rounded-md` (6px)
  - Hover: `#d0d6e0`
- **Ghost:**
  - Background: `rgba(255,255,255,0.02)`
  - Text: `#d0d6e0`
  - Border: `1px solid rgba(255,255,255,0.08)`
  - Hover: `rgba(255,255,255,0.04)` text `#f7f8f8`
- **Icon:**
  - Size: `40px × 40px`
  - Border-radius: `rounded-full`
  - Background: `rgba(255,255,255,0.03)`
  - Border: `1px solid rgba(255,255,255,0.08)`

### Pill / Badge
- Background: transparent
- Text: `#d0d6e0`
- Border: `1px solid #23252a`
- Border-radius: `rounded-full` (9999px)
- Padding: `4px 12px`
- Font: `12px weight 510`
- **Success variant:**
  - Background: `#f7f8f8`
  - Text: `#08090a`
  - Border: none

### Timeline
Timeline entry sits in the navigation island under the `Signal` group. Timeline is the default route at `/explore/timeline`.

- **Page layout (top to bottom):**
  - Controls bar: metric toggle (`Activity | Tokens`), Project filter, Year picker, right-aligned summary meta (`N sessions · N turns · N tokens` in Berkeley Mono `text-quaternary`).
  - Heatmap inside a Level-1 surface card (`rgba(255,255,255,0.02)` bg, `border-default`, `rounded-lg`, `padding 20px 22px 18px`).
  - Event list: chronological, newest first, grouped by day → project → expanded sessions.

- **Summary scope:** All three header totals apply the selected Year (Jan 1 through Dec 31) and Project across the complete range, independently of event-list pagination or the active metric tab. Sessions count sessions created in that range; Turns sum those sessions' cumulative turns. Tokens sum the same daily values used by the Tokens heatmap: matching source events by local `occurred_at`, plus uncovered historical session totals at their UTC creation dates. Loading or failed metrics show an em dash; a successfully queried empty range shows zero. Keep the existing summary layout and labels.

- **Heatmap (contribution graph):**
  - Grid: 53 weeks × 7 days, scoped to the selected calendar year (Jan 1 → Dec 31). Future cells render as bucket 0.
  - Cell size is responsive to the card's available width: distribute 53 week columns across the content area after the day-label column, clamped to compact readable squares. Default desktop target is roughly 10-18px cells with a 3-4px gap; cells remain square with `border-radius: 2px`.
  - Day-of-week labels (M / W / F) in `text-quaternary` Berkeley Mono `9px` — present, not loud.
  - Month strip on top in `text-quaternary` Berkeley Mono `10px`, `letter-spacing 0.04em`, uppercase.
  - 5-bucket grayscale luminance, scaled relative to selected metric's distribution:
    - 0: `rgba(255,255,255,0.04)`
    - 1: `rgba(255,255,255,0.15)`
    - 2: `rgba(255,255,255,0.30)`
    - 3: `rgba(255,255,255,0.50)`
    - 4: `rgba(255,255,255,0.78)`
  - Tooltip (Berkeley Mono, `surface-overlay` bg, `border-default`, `shadow-md`):
    - `Activity` mode → `<N> sessions · <N> turns` headline + `<date>` subline.
    - `Tokens` mode → `<N> tokens` headline + `<date>` subline.
  - Footer below grid: window caption (`Jan 1 → Dec 31, YYYY`) on the left, `Less … More` legend with 5-cell gradient on the right.
  - Click cell → scrolls event list to that day's heading.

- **Metric toggle (Radix Tabs):**
  - Two options: `Activity` (default, composite of `sessions + turns`) and `Tokens`.
  - Implement with the shared shadcn/Radix Tabs primitive so the control exposes `tablist`/`tab` semantics and `aria-selected` state.
  - Use the shared Tabs default sizing directly, but map the Timeline instance to OhMyC surface colors: `border-default`, `rgba(255,255,255,0.02)` list background, `rgba(255,255,255,0.08)` active tab background, `text-primary` active text. Do not add Timeline-local `h-auto` or `py-*` overrides.
  - Align height with the Project and Year Select triggers in the same row by using the shared default Select size, not `size="sm"`.

- **Year picker (dropdown):**
  - Lists only years with ≥1 session (no empty years).
  - Same chrome as the Project filter (`rounded-md`, `border-default`, `padding 7px 10px 7px 12px`).

- **Day heading:**
  - Berkeley Mono `13px / 510 / text-primary`, sticky, `padding 12px 8px 6px`.
  - Trailing summary in Berkeley Mono `text-quaternary` (`5 sessions · 142 turns · 410k tokens`).
  - Sticky background uses `linear-gradient(to bottom, var(--bg-marketing) 70%, transparent)` so content slides under cleanly.

- **Project rollup row:**
  - Collapsed: `padding 7px 14px`, `margin-bottom 1px`, `rounded-md`. Open: `padding 10px 14px` for breathing room above expanded sessions.
  - Hover bg `rgba(255,255,255,0.02)`.
  - Anatomy: `[caret] [project name in Inter 13/510] [counts in Berkeley Mono 12 text-tertiary] [right: time-range Berkeley Mono 11 text-quaternary]`.
  - Counts: `N sessions · N turns · Nk tokens · N tools · N skills`. **Counts only — no names.**
  - Caret: lucide ChevronRight, rotates 90° on open, `text-tertiary` → `text-primary` when open.

- **Expanded session rows:**
  - Indented 28px under rollup, with a 1px `border-subtle` left rail (no vertical connector lines).
  - Two lines per row:
    - Line 1: `[8px grayscale dot] [summary 14/510 text-primary, ellipsis] [right: HH:MM · <duration> Berkeley Mono 11 text-tertiary]`.
    - Line 2 (Berkeley Mono 11 text-tertiary, indented 20px): `<turns> · <tokens> · <N> tools · <N> skills`.
  - Dot intensity matches the day's heatmap bucket (l1/l2/l3 grayscale variants).
  - Summary rendering rule:
    - `summary_source = 'auto'` → render plain (curated title).
    - `summary_source = 'first_message'` → wrap in typographic quotes (`""`) — quote marks are the trust signal for raw user input.

- **States:**
  - First-load (no DB): centered card, "Setting up your timeline. This runs once and indexes your past Claude Code sessions." No skeleton.
  - Empty (no sessions ever): centered card, "No Claude Code sessions yet. Run a Claude Code session in any project and your activity will show up here."
  - Filter empty: inline `text-tertiary` Berkeley Mono row with `border-subtle` top and bottom — `No sessions match the current filters. [Reset filters]`.

### Menubar Popover
The macOS menu bar itself displays two fixed-width columns: `Tokens` and `Sessions` above their values, in a compact 22pt-high native template image. Labels use the system font; values use larger monospaced digits. macOS supplies foreground contrast for light/dark backgrounds and selection. The drawing is 120pt wide (128pt including native button insets) and keeps the existing left-click popover and right-click menu.

- **Usage basis:** Tokens use source-event `occurred_at` for sessions with matching events; sessions without any matching events retain their lifetime token totals on their creation date. The Sessions KPI independently counts `sessions.started_at`, regardless of token events or coverage. Stored `usage_mode` is ignored. The right-click menu contains only Open OhMyC and Quit OhMyC. Preserve the popover layout without adding scope text. The popover retains its rolling 16-week window; its Sessions total retains the existing UTC creation-date boundaries. Event tokens use local calendar dates, while legacy tokens retain UTC creation dates.
- **Chart tooltips:** Both the area chart and heatmap currently show usage by events. Their daily Sessions count distinct sessions with matching token events on that local `occurred_at` date, including continued old sessions and counting multiple events once. It is independent of the creation-based Sessions KPI, and daily active counts must not be summed into that KPI. Legacy totals without events add Tokens only, not inferred active sessions. A future chart that explicitly shows sessions by creation would use `sessions.started_at` for its tooltips; this change adds no display toggle.
- **Period:** Current local calendar week (Monday 00:00 inclusive to next Monday 00:00 exclusive), counting sessions started within it independently of event-time tokens plus legacy tokens from sessions started within it. Tokens count input, output, and cache once: Codex input already includes cache; other stored sources add cache separately. This definition is shared with Timeline. These are recorded totals, not live inference throughput.
- **Refresh:** A Rust background worker reads SQLite immediately and every 30 seconds, independently of webview visibility. Recompute local calendar-week boundaries on each read, including timezone/DST changes; update the native image only when displayed values change.
- **States:** A valid empty day shows `0`. Missing/unreadable data shows an em dash, never fabricated zeros. When the token event table is absent or empty, Tokens retains the old session-total statistics. Each source/session uses either events or its lifetime total, never both. Tooltip and accessibility text identify OhMyC, the local date, exact totals, and the token definition. No count-up or ambient motion. Other platforms retain their existing tray icon.

The desktop menubar popover is a compact monitor surface, not a miniature full page. It should feel like the same activity instrument as Timeline, compressed into a Tauri popover window.

- **Container:** The native popover retains its original 367 × 340pt size. Fill the available popover window with a responsive `w-full max-w-sm` content box rather than hard-coding the pixel width from the reference HTML. Height is content-driven. The Tauri window supplies transparent desktop blur; UI chrome supplies the themed tint, border, clipping, and overlays.
- **Token contract:** Components consume `--menubar-*` tokens for popover background/border/shadow/optional clip/stripe, title prefix/type/glow, chart stroke/fill/peak, KPI typography/color, label type, footer meta, and Open action. `:root` provides reusable defaults; themes override only their visible differences.
- **Header:** `Activity` stays a compact uppercase signal label. Prefix is themeable (`//`, `>`, `▌`, `▸`) through CSS, not duplicated in JSX.
- **Persistent layout:** There is no chart switch inside the Popover. Settings → Menu bar selects one of four real-data presets: `area` (Trend & Quota), `bars` (Columns & Quota), `heatmap` (Bricks & Quota), or `quota` (Quota Focus). The resolved `menubar.view` persists across restarts and synchronizes across windows through the existing settings event; it never changes Quota polling.
- **Settings gallery:** The Menu bar section uses a horizontal scroll-snap carousel with large shared-component previews, arrows, pagination dots, keyboard/touch navigation, and an explicit Apply action. Browsing does not write settings. Quota Focus shows pressure plus four providers, with a named keyboard-accessible scroll region when content overflows.
- **Preview motion:** Only Settings previews use the approved perspective, pointer-follow tilt, local monochrome glow, and `scale(1.02)` on fine-pointer hover. Listeners live on a stable outer slide with a 12px hover allowance. Coarse pointers and reduced motion disable tracking and glow; the actual Popover never adds this motion.
- **Line chart (`area`):** A clean area chart with hidden axes that plots a centered 7-day triangular-weighted mean (weights 1-2-3-4-3-2-1, renormalized at the edges) with a monotone curve, so idle days and one-off spikes don't flatten it into a floor line and nothing overshoots below zero. No future padding; the peak marker sits on the smoothed maximum. Tooltips keep the raw day's sessions and tokens and add the smoothed `trend ≈ N/day`. Use theme stroke/fill/peak-marker tokens, but do not add visible grid lines, tick labels, or chart furniture in the popover.
- **Column chart (`bars`):** One column per day, drawn from theme chart tokens. The linear scale is capped at 4 × the 75th-percentile active day, but only when the largest day exceeds it. Above-cap columns reach past a dashed cap line with a transparent break gap, and only the largest is labeled (`↑ 85M`); the cap line carries a quiet `N cap` label on the side away from it. That cap marking is the only chart furniture allowed in the popover. Idle days render as a 1px baseline tick. Tooltips show raw values and flag above-cap days as not to scale.
- **Heatmap:** 16 weeks × 7 days, same five-bucket activity model as Timeline. Keep the grid readable inside the popover width; do not force reference-image dimensions if they clip the grid.
- **Numeric units:** Token totals, peak values, and chart/heatmap tooltips use decimal K → M → B → T (then P/E), at most one decimal, without trailing `.0`. Promote rounded values at unit boundaries (`999,999` → `1M`); use the same units as the native menu bar.
- **KPI/footer:** Three compact KPI cells (`Tokens`, `Sessions`, `Peak`) plus peak-day meta and Open action. Numeric treatment is themeable: monochrome/CRT/arcade/HUD variants should come from tokens, not component branches. Cyberpunk may keep interior HUD typography/color, but the macOS menubar popover should not use a hard HUD outer frame.

### Quota
Quota lives in the navigation island under the `Signal` group (Monitor, Timeline, Quota) at `/explore/quota`; keycap `Q`, keyboard `g q`. It shows subscription quota for the user's coding CLIs (Claude, Codex, Cursor, Grok, Gemini, Kimi, OpenCode Go, GLM) from the read-only `ohmyc-core::quota` module. Reference mockup: `assets/quota-mockup-20261001/index.html`.

- **Page layout:** title row (`Quota` + subtitle) with an icon-only Refresh action carrying a tooltip (`Refresh quota now`); the freshness meta (`updated N min ago · every 5 min`) sits at the right end of the bottom legend row, out of the title row. Below the title a uniform 2-column grid of provider cards (no featured variant, per the card-grid rule). No first-paint skeleton — cards render directly in their current state.
- **Pressure band:** between the title row and the card grid, a hero band shows two aggregates computed from account-level windows only (model-specific windows — Claude's sonnet, GLM's mcp counter — never aggregate). `avg` is the mean of per-provider **billing windows** (monthly if present, else weekly; 5h/daily are rate valves and never average in — providers without one don't count), `peak` is the max across ALL account windows (5h included). The big number is `AVG N%` (total subscription consumption); the bar is `peak`, captioned `PEAK N% · provider window · reset`. The right side carries `most constrained X · Y` / `resets in …` / `N of 8 above 50%`. With no data the band hides entirely.
- **Provider card (Level-1 surface):** header row = provider name (display font, 14px/590) + plan pill + provenance marker (`official` solid dot / `experimental` hollow dot) at the right. Body = one row per quota window, then an optional meters row separated by a `border-subtle` top rule.
- **Window row anatomy:** `[window label mono 10px uppercase] [bar] [used% mono 12px/510 right-aligned] [reset countdown mono 10px text-quaternary]`. Window labels derive from `windowSeconds` data (`5H` / `WEEK` / `MO`), never from hardcoded provider assumptions — providers return whatever windows they actually have (Kimi's new plans have no weekly row; Cursor has only `MO`).
- **Quota bar grammar:** track `var(--heat-0)`, fill uses the heatmap grayscale ladder in four tiers (`--heat-1` <25%, `--heat-2` 25–49%, `--heat-3` 50–74%, `--heat-4` ≥75%), 6px height, 3px radius. The **pace tick** is a 1px `text-quaternary` vertical line with a 4px dot cap marking the time-elapsed position within the window: fill behind the tick reads as on-pace, fill past the tick reads as burning ahead of time. A pace note line (mono 9px, e.g. `pace +21% ahead — runs out before reset`) appears only when a window is ≥5 points ahead of its tick. Windows lacking `windowSeconds` or `resetsAt` render no tick.
- **Meters row:** non-percentage facts (credit balances, extra usage, banked resets) as inline mono 11px facts (`credits $766.76`), never as bars.
- **State cards:** `NotLoggedIn` / `TokenExpired` / `RateLimited` render the card dimmed with a short recovery hint in mono (e.g. "open the official CLI once to refresh") — credentials are read-only by design, so the hint always points at the official CLI. Providers whose CLI renews tokens on its own (Kimi's ~15-min access tokens, Gemini) override the hint with a self-healing note ("quota returns automatically on the next poll") — telling the user to act would be misleading. **Transient failures (TokenExpired / RateLimited / Error) keep the previous good snapshot's bars and meters, dimmed, with a stale note carrying the failure reason and the data's age** (`Showing last good data from N min ago`); the failure badge stays. `Unsupported` renders a "Polling disabled" card carrying the backend's opt-in message (e.g. Claude's `OHMYC_QUOTA_CLAUDE_ENABLED=1`). Unknown values render `—`, never a fabricated 0%.
- **Menubar popover section:** below the Activity KPI cells, a `Quota` section lists the 3 most-constrained providers (highest used% across windows). Displayable means status `Ok` *or* still carrying stale bars from the merge — the popover is an early-warning surface and must not vanish during a network blip; stale entries render dimmed and the header age tracks the shown providers. Above the list, two thin pressure strips mirror the page band: `avg N%` (mean of per-provider account-window maxima) and `peak N% · provider window · reset` (their max) — the popover answers both "how consumed overall" and "how close to throttled" at a glance. Each provider is a block: name line, then one row per account-level window (`[2-char window tag] [full-width bar] [pct · reset]`). Model-specific windows (e.g. Claude's Sonnet weekly) stay on the main page and never enter the popover. Remaining displayable providers collapse into `+ N more`; navigation stays on the popover's existing Open action — the Quota section does not add its own.

### Desktop Assistant Panel
A floating macOS panel that answers one question: which agent session needs me, and take me there. It is off by default and macOS-only.

- **Enablement:** Settings → Appearance holds the panel switch (`assistant.enabled`, default off, `OHMYC_ASSISTANT_ENABLED` overrides). Off means fully off: no panel window, no event socket, no host watcher. The tray right-click menu is unchanged. The switch is hidden on Windows and Linux.
- **Window:** a non-activating floating panel. It stays above other windows, joins all Spaces, and sits over fullscreen apps. Interacting with it never activates OhMyC or brings the main window forward; the user's terminal stays the active app. It takes key status only while expanded and gives it back on collapse.
- **Key display:** When the panel is enabled, Settings → Appearance offers Off (default), Keycaps, Caption and HHKB. The US HHKB has blank sculpted keycaps. Show characters and shortcuts in the caption only. When key display is on, an Input appearance control offers System (default), Light and Dark for Keycaps, Caption, HHKB and mouse clicks. Mouse clicks (off by default) briefly highlight the left, middle or right button beside the keys or alone. Use the same input scope as keys. Do not collect pointer coordinates for feedback. System follows macOS appearance live. An explicit selection persists across mode switches and restarts. Light uses warm ivory and dark uses graphite. A pressed HHKB cap sinks and switches to the contrasting shade. Reduced motion keeps only the contrast change. Default to OhMyC windows, skipping sensitive fields and pasted text. Global is an explicit macOS opt-in with a permission check and a warning that others can see pressed keys. For other apps show only the current physical US key and modifiers, never composed text or a history. Pause during macOS secure input. Switching the panel or key display off resets Global. Persist preferences only. Show feedback below Mini, above it near the bottom edge. Leave Mini fixed and let clicks pass through the display. Follow reduced motion.
- **Mini:** the anchor is a 48px transparent OhMyC computer above a 112 × 36 control bar. While any session is working, the screen cursor blinks in Expressive mode, lit for 600ms and dark for 400ms. Calm mode or reduced motion keeps it lit. The cursor turns off when no session is working. Double-click the computer to open the last selected agent's queue. Click it once to close the full panel. Dragging moves Mini without opening or closing the panel. Keyboard activation toggles the panel. On first use, prefer the latest unread session's agent, then the first visible agent. The empty state still exposes the controls.
- **Controls:** from left to right, show agent quotas, the task queue, or unread sessions. The task queue shows active work, pending approvals and unread outcomes across agents, newest activity first. Keep one row per session as its status changes. Show a dot for unread outcomes and keep the computer cursor tied to active work only. Only the bell shows the total number of unread sessions, hidden at zero. Hovering over the quota control with no mouse button pressed previews quotas without taking focus. Clicking the quota control pins the rail. Clicking an active control again returns to Mini, including the quota control while the full panel is open. After closing quotas, move off the control and back to preview them again. The anchored Mini stays in place while the content opens on the available side.
- **Unread:** show the latest reply beside Mini with up to two card edges behind it. Click a stack or the bell to open the flat, newest-first list across agents. A single reply opens its session. Each 64px row has an agent glyph, title, project, time and a second line with available reply text or honest status. Use 8px gaps, a 400px height limit and fade only the scrollable edges. A new user prompt acknowledges only the previous result in that conversation. Main and side conversations are independent. Closing a view from Mini or pressing Esc in the unread list hides the current preview and keeps the replies unread. A new unread turn can show it again.
- **Rail and full panel:** keep the 56 × 400 rail, 32px quota rings and percentage labels. Unknown quota remains dashed with an em dash. Existing approval indicators stay distinct from unread replies. Clicking an agent opens its 536px queue beside the rail. Clicking the active agent or pressing Esc returns to the rail. Mirror at the right screen edge.
- **Queue header:** drag region; `OhMyC <Agent>` on the left, `N sessions` on the right. Nothing else: no status dot, no `Local` label, no caption row. Rows start directly under the header, already sorted attention-first, so the order needs no label.
- **Queue rows:** 46px flat rows, no cards. Left: title (13px, weight 510, single-line ellipsis) over the latest unread reply preview when available, falling back to `<Agent> / <project>`. Right: status shape and label, relative time (`2m`, `1h`), return arrow.
- **Queue membership:** a session appears while a client reports it open, a tracked host is running a turn, or an approval or outcome needs attention. Opening a conversation can add it before the first prompt. Switching or closing the last client removes an idle row. Client reports expire after 30 seconds. A running turn loses its `Working` status if its host stays disconnected for 30 seconds. Claude Code supplies its open interactive conversations through Agent View. Codex reports through hooks, which have no lasting connection: a Codex session stays listed for 2 hours after its last reported activity, or up to 4 hours while a turn is running, and leaves at once when Codex reports the session ended. Browse older conversations in Timeline.
- **T3 Code** keeps a rail slot with the live hosts while its local v2 snapshot is available. Show active runs or unseen outcomes and explain when neither is present. Its T3 label has no independent subscription quota. Open the exact environment and thread through the desktop link. Keep the reply unread until a visit is observed or the user marks it viewed.
- **Antigravity Desktop** uses open conversation locks for presence and Timeline hooks for turn results. Side questions share their parent row. Keep that row in the task queue while any conversation is running. Show the newest unread outcome first, and acknowledge only that conversation when opening the reply. Opening ongoing work from the task queue does not clear a concurrent reply. While the app is running, an unread reply stays reachable after switching conversations. A jump uses the exact conversation ID exposed through macOS Accessibility, without opening search. In a two-pane horizontal split the target pane must also gain focus. Without Accessibility permission, the panel can only bring the running app forward. It verifies the foreground app before reporting the switch. If Antigravity is in front but the conversation is unconfirmed, the panel shows an inline hint, leaves the keyboard with Antigravity and keeps the reply unread.
- **Status grammar:** every status carries a shape and a text label. The order is `Needs approval`, unread `Replied`, `Failed`, or `Interrupted`, `Working`, and `Open`. Within a group, most recent activity comes first. Unread replies use the time the turn finished so a presence update cannot promote an older reply.
- **Jump availability:** jump targets an existing client with a supported locator. A Codex row opens its thread in Codex Desktop, and counts as landed only when Codex is frontmost and reports that thread as a window's current route after the click; a thread that was already selected reports nothing, so it stays unread until marked viewed. A session can show its status while jumping is unavailable.
- **Unread rule:** Expanding, switching agents and pressing `Esc` keep replies unread. A confirmed jump acknowledges the clicked turn. A verified follow-up prompt acknowledges an earlier result in that conversation, even when submitted directly in the host. T3 Code also reports native visits. If a jump cannot be confirmed, keep the panel open with an inline hint and leave the row unread. Users can choose `Mark viewed` on hover or focus, or press `m`. Rows with no jump target explain why inline.
- **Approval badge rule:** clicking a `Needs approval` row only jumps. The badge drops when the host reports the request resolved.
- **Keyboard:** `↑`/`↓` move, `↵` opens the original session, `m` marks viewed, `Esc` collapses. The footer shows `↑ ↓ Navigate  ↵ Open original` and `Esc Compact`.
- **Theme and motion:** existing theme tokens only, all five themes; named transition properties (never `transition-all`); no motion under `prefers-reduced-motion: reduce`. The panel fills its whole window, and the page-level scanline and vignette overlays are off in this window: it is transparent, so anything drawn outside the panel shows up on the desktop behind it.

### Monitor
Monitor entry sits in the navigation island under the `Signal` group above Timeline. Monitor is available at `/explore/monitor`; Timeline remains the default route at `/explore/timeline`.

- **Purpose:** Make OhMyC memorable as the user's personal Coding Monitor. The page should feel closer to a GitHub profile for AI coding activity than to a configuration dashboard.
- **Composition:** Lanyard-left, stats-right signal surface inside the headerless island shell:
  - Do not render any standard app header above the WebGL stage.
  - The navigation island floats over the stage and may collapse to a single icon badge to give the WebGL scene more room.
  - Left/center-left: React Bits Lanyard/WebGL identity object as the page's primary subject, large enough to define the route.
  - Right: display-scale animated stats stack, not cards. Use big numeric type with small labels (`842 / sessions`, `18.4M / tokens`, `2.3k / turns`).
  - Background: orbital traces and faint activity signal support the Lanyard/stats relationship, but should not compete with the numeric stack.
  - Surrounding field: AI-native telemetry should read as signal, not dashboard. Use sparse nodes, orbital traces, terminal fragments, model/session pulses, faint activity particles, and animated numeric readouts.
- **Stats:** Pull from Timeline data first, but expose only 2-3 numbers on this page. The rest belongs on Timeline. Preferred treatment is large typographic stats (`842 sessions`, `18.4M tokens`, `2.3k turns`) with animated number transitions. Project pulse and activity density should be visualized as ambient signal fields, not boxed widgets.
- **Visual rules:** The page theme is the Lanyard stage. Explorer chrome stays monochrome; the central WebGL stage may use a very deep black-violet/graphite tone when it matches the React Bits Lanyard component, but avoid bright purple/blue AI cliches, orbs, bokeh blobs, and marketing hero copy.
- **Implementation posture:** HTML mockups are layout references only. The real visual decision should happen in a small R3F/Drei spike because DOM mockups cannot show 3D text depth, Rapier dragging, Billboard behavior, bloom/depth effects, or Lanyard/stats occlusion.
- **3D scene split:** Put Lanyard, display-scale stats, animated numeric transitions, orbital traces, particles, and signal text inside the React Three Fiber canvas when the spike proves this reads better. Use DOM only for Explorer chrome, command palette, route controls, accessible fallback labels, and stats count-up if Canvas typography creates readability or implementation friction.
- **Interaction:** The Lanyard may be draggable/physics-driven. Stats should animate as kinetic typography in the scene. Data controls should remain conventional and compact; do not replace Timeline's detailed filtering on this page.
- **Monitor navigation island:** The Monitor navigation island should identify `OhMyC` and expose only essential navigation: Monitor, Timeline, Agents, Commands, Skills, Plugins, plus command palette access. Expanded width targets `216-224px`; collapsed state is only a `52-56px` icon badge using a temporary `lucide-react` icon. Use rounded 12px corners, subtle border, translucent panel background, and no full-height page rail or collapsed mini rail. Later brand-icon replacement should touch only the collapsed badge icon and expanded brand mark.

## File Structure

```
packages/ui/src/
├── app.tsx              # Top-level routes
├── explorer.tsx         # Current Explorer route shell + route rendering
├── globals.css          # Design tokens + spacing scale
├── components/
│   ├── sidebar.tsx      # Current navigation component; target is floating island
│   ├── header.tsx       # Retired global header; remove from primary route shell
│   ├── command-palette.tsx
│   ├── command-palette-trigger.tsx # Optional island trigger, not header chrome
│   ├── section-header.tsx
│   ├── entity-card.tsx
│   ├── entity-detail.tsx
│   ├── source-switcher.tsx # Move into page-body controls when used
│   ├── timeline/
│   │   ├── timeline-view.tsx
│   │   ├── contribution-graph.tsx
│   │   └── event-list.tsx
│   └── ui/              # Shared primitives
```

## Layout & Interaction

The visual system above is settled. This section governs **how the app is laid out and operated** — what lives where on the page, what the keyboard does, and which surfaces are the canonical entry points. Visual changes go in the sections above; placement / behavior changes go here.

**Master thesis:** OhMyC uses a headerless personal monitor shell. A floating collapsible navigation island is the only persistent chrome; every primary route renders its own content full-height underneath it. Monitor owns the memorable first impression, Timeline remains the detailed activity surface, Quota tracks external subscription limits across coding CLIs, and Agents, Commands, Skills, and Plugins remain the resource library. Hooks, MCP, and LSP no longer have top-level UI entries, though lower-level config APIs remain available for configuration flows that need them. Settings returned on 2026-10-31 as `/explore/settings` (keycap E): a focused page for quota polling switches, menu bar layout and visibility, and appearance — not a general config admin. Profiles were archived on 2026-06-16 behind the Git tag `archive/profiles-before-removal-20260616` and are no longer part of the active product.

### Default route
- Landing route is `/explore/timeline`.
- The wildcard fallback (`*`) also redirects to `/explore/timeline`.
- Rationale: Timeline gives immediate evidence that OhMyC is connected to the user's local activity. Monitor becomes the memorable identity surface, while Agents, Commands, Skills, and Plugins remain resource library routes.

### Command palette (primary action surface)
- **Placement:** No persistent header pill. The command palette is always available through ⌘K/Ctrl+K. If a visible trigger is needed, render it as a compact action inside the navigation island, not in a global top bar.
- **Visible trigger anatomy (optional):** `[search icon 14] [⌘K]`
  - Height: `32-36px`
  - Border-radius: `8px`
  - Background: `rgba(255,255,255,0.02)`
  - Border: `1px solid rgba(255,255,255,0.08)`
  - Keycap: `11px / weight 510 / text-quaternary`, `1px solid rgba(255,255,255,0.08)` border, `rounded-sm`
- **Open behavior:** ⌘K (or Ctrl+K) anywhere, or click the optional island trigger. Opens a centered dialog at Level 4 elevation (`#191a1b` + dialog shadow stack), 640px wide, max-height 480px, with backdrop dim `rgba(0,0,0,0.6)`.
- **Command groups (in order):**
  1. **Go to** — `Monitor`, `Agents`, `Skills`, `Commands`, `Timeline`
  2. **Updates** — check for updates and select the `stable` or `canary` update channel. **Timeline plugin** opens a separate dialog for each installation’s consent, update status and recovery. For verified OpenCode npm pins, show the pinned and target versions together and explain that management replaces the pin. Leave each installation unchecked. The onboarding gate also links to this dialog when history is unavailable.
  3. **Search** — typed-in token searches across agents, skills, and commands
  4. **Theme / Intensity** — existing appearance commands
- **Keyboard map (inside palette):** ↑/↓ navigate, ↵ run, Esc close.
- **Global keyboard map (when palette is closed):**
  - `g m` — go to Monitor
  - `g t` — go to Timeline
  - `g q` — go to Quota
  - `g a` — go to Agents
  - `g s` — go to Skills
  - `g c` — go to Commands
  - These bindings are silent when focus is in a text input.

### Header chrome
There is no standard header chrome. Breadcrumbs, source switchers, search triggers, and contextual actions must not create a persistent top bar.

- Breadcrumbs are optional page-body metadata, not global chrome.
- Source switchers move into page controls on Library/Timeline surfaces when they are needed.
- Monitor should stay headerless and full-bleed so the R3F/Drei stage owns the first impression.

### Explorer view rules
- **Default shell:** every route uses the navigation island plus route-owned content. Do not wrap all pages in a shared `max-w-6xl p-10` shell.
- **Island-aware content offset:** non-Monitor routes start from the workspace to the right of the expanded navigation island (`~280px` desktop, `~260px` tablet) with normal top/right/bottom page padding. The route content is left-aligned within that workspace; do not use the old header-era `mx-auto` centering shell that recenters content across the whole viewport.
- **Monitor:** full-bleed stage under the floating island.
- **Existing route migration scope:** Timeline, Agents, Commands, Skills, and Plugins keep their existing internal layout and information architecture. The shell migration removes the global header, replaces the docked sidebar with the floating navigation island, and preserves each route's current page body structure.
- **Timeline:** keep the current Timeline internals: title/description, controls bar, heatmap card, recent activity header, and event list. The route itself becomes headerless and the island overlays outside the page body.
- **Library pages:** Agents, Commands, Skills, and Plugins keep their current SectionHeader, two-column EntityCard grid, detail views, empty states, and page-body controls. Do not redesign these pages while migrating the shell. Skills is the one exception: its own page header, the Agent tabs (All agents plus one tab per registered agent, each showing recorded uses, share of all uses, and used-skill count), and the Top 3 usage leaderboard come first, and the full library follows under an `All skills · N` label as activity tiers (prototype B in `~/.gstack/projects/JiangWeixian-claudeui/designs/skills-library-20261130/index.html`): Active (used in the last 4 weeks; 12-week sparkline, last-4-week uses with change against the prior 4, all-time uses), Fading (last used 4–11 weeks ago; sparkline, last used, all-time uses), Dormant (12 weeks or more; compact pills with last used and uses), and Never used (installed skills with no recorded use, a three-column list plus a note on their estimated token cost). Recorded usage, not the folder scan, decides the Top 3 and the first three tiers. A skill is one row per name; a recorded name matches a scanned skill by `id` or by `pluginName:id`. Every row names its Source with a deliberately small taxonomy: plugin skills name the plugin; explicitly global skills (global scope or global/shared source kind) retain their npx skills repository, symlink target, or global folder; everything else reads just `Project`, never the project's name, including a recorded name the scan didn't find (shown faded). Each count in the All skills summary line has a hover/focus tooltip explaining its time range and interpretation; on a single-agent tab, Never used's tooltip warns that the absence is scoped to that agent. Tier headings stay plain text because each panel already prints its rule beside the heading. Source is a column in the Active and Fading rows (from `md`), in the Top 3 (from `lg`; below that an uninstalled row shows it under its name), and follows the name in Dormant pills and Never used rows. Rows open the routed detail page (`/explore/skills/:skillName?locatorId=…`) rather than the in-page detail panel; a recorded name with no scanned match is not a link and shows no description.
- **Card grid:** uniform 2-column grid. No `featured` variant — every card has equal weight. Featured-card emphasis was a holdover from a different IA and undermines scanability.
- **Plugins page:** starts directly with the Plugins section header and inventory cards. The former Environment summary was removed because workspace-level Hooks/MCP/LSP counts are no longer part of the top-level Explorer IA.
- **Skeletons:** removed for first paint. The Explorer reads from local config files — load is fast enough that skeletons flash and create perceived jank. Show content directly; if a future async source is added, reintroduce a single subtle pulse, not the multi-row skeleton.

### Wireframe reference
- **Layout & Interaction wireframe index:** `~/.gstack/projects/JiangWeixian-claudeui/designs/layout-interaction-20260426/index.html` — historical per-screen files. Profiles-related screens are archived references only after the 2026-06-16 removal.
- **Coding Monitor mockup:** `~/.gstack/projects/JiangWeixian-claudeui/designs/coding-monitor-20260617/index.html` — active design direction for `/explore/monitor`: headerless full-bleed WebGL stage, floating collapsible navigation island, left/center-left React Bits Lanyard, right-side display-scale animated stats, sparse orbital signal field, and compact activity strip.
- **Timeline wireframe:** `~/.gstack/projects/JiangWeixian-claudeui/designs/timeline-20260430/wireframe.html` — single Timeline screen: navigation entry, controls bar, 53×7 heatmap, day/project/session event list.
- Open the relevant wireframe before changing the surfaces it covers — placement is settled there, not in this doc.

## Decisions Log

| Date | Decision | Rationale |
|------|----------|-----------|
| 2027-01-01 | Offer explicit consent for pinned OpenCode installations | A pin may come from the installation instructions. People can keep it or choose to follow OhMyC releases after reviewing the change. A new manual pin requires a fresh choice. |
| 2026-12-31 | Keep Timeline plugin controls in Updates and onboarding | People can review individual installations before granting automatic updates and stop management even when local history is unavailable. |
| 2026-12-25 | Keep unread outcomes and pending approvals in the waveform task queue | Users can follow a task through completion without switching to the bell. A new prompt acknowledges the preceding result in that conversation. |
| 2026-12-24 | Make cross-app key feedback opt-in and retain the T3 Code rail entry | Keep feedback local to OhMyC by default. Show one physical key combination at a time across apps with permission. A connected T3 Code source stays discoverable between tasks. |
| 2026-12-21 | Add T3 Code as a local thread source | A thread can change providers. Keep one row per T3 thread and leave quota with the provider. |
| 2026-12-19 | Blink the Mini cursor once a second while a session is working | A blinking terminal cursor makes ongoing work visible at a glance. Calm mode and reduced motion keep the cursor steady. |
| 2026-12-18 | Click the computer once to close the full panel. Closing a view from Mini hides the current unread preview. | A single unread card looks the same as its list. Returning to Mini makes the close visible and keeps the unread count on the bell. |
| 2026-12-17 | Double-click the Mini computer to toggle the panel and hover over the quota control to preview the rail | Users can grab and move the computer without opening either view, even on a short drag. |
| 2026-12-17 | Add Mini with separate entry points for the full panel, quotas, working sessions and unread replies | Keep the desktop footprint small while preserving one-click access to the last agent. A steady cursor and the bell convey independent states. |
| 2026-11-08 | Move Popover layout selection into a real-data Settings gallery; remove the temporary Area/Heatmap switch | Layout preference is low-frequency and benefits from visual comparison. Shared components keep previews truthful, `menubar.view` persists without changing Quota polling, and the approved pointer motion stays confined to Settings. |
| 2026-10-12 | Use event-time tokens with legacy fallback and independent session-start statistics; remove the native usage-mode switch | Sessions must include zero-token and uncovered history; installation alone enables the behavior. Uncovered historical sessions retain their cumulative Tokens at creation time, without requiring backfill or double counting event-backed sessions. |
| 2026-10-12 | Keep event-based chart tooltips separate from the creation-based Sessions KPI | User clarified that both popover charts remain by events: daily Sessions counts active event-backed sessions. Creation time belongs to the 16-week Sessions total and any future by-session chart. |
| 2026-10-12 | Scope all Timeline header totals to the complete selected Year and Project | Replace the mixed global Sessions count and paginated-list Turns/Tokens totals with full-range daily aggregates. Tokens share the heatmap's event-time and legacy compatibility rules; list pagination cannot change the totals. |
| 2026-09-28 | Replace the desktop app logo with the approved paper-clay computer | User selected the Pebble computer design; regenerate the existing bundle icon paths so packaged apps and README artwork use the same identity. |
| 2026-09-27 | Keep Timeline project headers the same height when toggled | Header padding and bottom margin stay constant; only the chevron and session content change on expand/collapse. |
| 2026-09-27 | Preserve existing layouts with usage-time statistics | User requested removal of the added scope text and restoration of the original popover height. UI additions require an explicit request; do not add scope labels to Timeline or rename existing Monitor/Timeline labels. The 2026-10-12 decision supersedes the statistics switch; scope explanations remain in the native tooltip. |
| 2026-09-27 | Native menu bar aggregates the current local calendar week | Monday-to-Sunday totals match the user’s calendar-week expectation; both metrics share the window and the tooltip identifies it. |
| 2026-09-26 | Show today's tokens and sessions directly in the macOS menu bar | Two compact label-over-value columns make activity visible without opening the app. Native template rendering adapts to menu bar appearance; a background read-only aggregate keeps updates independent of the React popover. Fixed width prevents neighboring items moving as totals change. |
| 2026-04-25 | Spacing: Tailwind classes | User prefers Tailwind over CSS variables for spacing |
| 2026-04-25 | Timeline icon: Mini graph | Superseded by 2026-06-17 navigation island grouping. Timeline still needs a recognizable activity icon, but the old sidebar-specific preview treatment is retired |
| 2026-04-25 | Cards: Featured variant | Superseded by 2026-04-26 uniform-grid decision. Featured-card emphasis was an IA holdover and is no longer active |
| 2026-04-25 | Dark theme only | App is developer tool, dark is standard |
| 2026-04-25 | No sidebar animation | Superseded by 2026-06-17 navigation island shell. The active-state principle remains: use instant or short fades, no sliding nav animation |
| 2026-04-25 | Monochrome palette | User requested dark + gray only, no accent colors |
| 2026-04-25 | Primary button: white | Inverted style for maximum contrast |
| 2026-04-25 | Relaxed letter-spacing | User found aggressive tracking too tight |
| 2026-04-26 | ⌘K is the primary action surface | Superseded by 2026-06-17 headerless island shell for visible placement. The CommandPaletteProvider remains the primary action surface, but any visible trigger belongs inside the navigation island |
| 2026-04-26 | Drop Explorer `featured` card variant | Equal-weight 2-col grid scans faster; emphasis was IA holdover |
| 2026-04-26 | Environment Summary on Plugins tab only | Superseded by 2026-06-16 Plugins Environment summary removal. Plugin pages now start directly with the section header and inventory cards |
| 2026-04-26 | Remove first-paint skeletons in Explorer | Local config reads are fast; skeleton flash creates perceived jank |
| 2026-04-26 | Reverse earlier "Featured variant" decision | Superseded by 2026-04-26 uniform-grid decision above |
| 2026-05-01 | Timeline lives under new sidebar group `Activity` | Superseded by 2026-06-17 `Signal` group in the navigation island. The activity-first rationale still holds, but the old Explorer sidebar grouping is retired |
| 2026-05-01 | Heatmap metric toggle = `Activity \| Tokens` (not Sessions/Turns/Tokens) | Activity is composite (sessions + turns); turns dominate naturally and that's the better intensity signal. Tooltip surfaces both numbers |
| 2026-05-01 | Heatmap range filter is a Year picker, not date-range presets | 53×7 grid is fundamentally a calendar year; arbitrary windows break the shape. Picker only lists years with activity |
| 2026-05-01 | Rollup and session meta lines show counts only (`N tools · N skills`), no names | Comma-separated names blow up row width and force truncation; counts give the same signal at a fraction of the visual cost. Names belong in a future hover/detail surface |
| 2026-05-01 | Expanded sessions use 28px indent + 1px `border-subtle` left rail, no connector lines | Vertical connectors read as gantt-energy; the rail is enough to communicate child-of-rollup |
| 2026-05-01 | Day headings sticky with fade-to-bg gradient under them | Content slides under the heading without a hard rule; matches the "no decoration" rule for chrome separations |
| 2026-05-01 | first_message summaries wrap in typographic quotes; auto summaries render plain | The quote marks are the trust signal — readers know unquoted text is a generated title and quoted text is what the user actually typed |
| 2026-05-13 | Header gains Explorer-only Source switcher next to the ⌘K pill | Superseded by 2026-06-17 headerless island shell. Source filters now belong in page-body controls, not persistent chrome |
| 2026-05-13 | EntityCard takes provider-supplied `badges`; per-entity-type switch removed | Schema branching belonged in the provider, not the card. Origin chip on the card header is `entity.origins.join(' · ')` so shared skills (claude · opencode · agents) read at a glance |
| 2026-06-16 | Profiles archived and removed from product/backend surfaces | The restore point is Git tag `archive/profiles-before-removal-20260616`; user `$OHMYC_HOME/profiles` data is left untouched but no longer read or maintained |
| 2026-06-16 | Settings UI removed from Explorer and ⌘K surfaces | Settings page entry points and components were deleted; `g s` now maps only to Skills. Lower-level settings APIs remain for non-page configuration flows |
| 2026-06-16 | Explorer resource tabs reduced to Agents, Commands, Skills, Plugins; Plugins Environment summary removed | The resource library now centers on the four core inventories while Timeline remains an activity route. Hooks/MCP/LSP remain lower-level config capabilities without top-level UI chrome |
| 2026-06-17 | Product positioning shifts to personal Coding Monitor | OhMyC should be remembered as an AI coding activity/profile surface first; resource management remains available but is no longer the product's primary mental model |
| 2026-06-17 | Add `/explore/monitor` as the memorable Activity entry | Monitor can use a React Bits Lanyard/WebGL identity object plus compact stats. Timeline remains the default detailed route at `/explore/timeline` |
| 2026-06-17 | Monitor route is headerless with a collapsible navigation island | Removing the header gives the WebGL stage room to own first impression; the floating island keeps navigation available without making the page feel like an Explorer dashboard |
| 2026-06-17 | All primary routes use the headerless navigation island shell | The app should feel like a personal monitor workspace, not an Explorer dashboard. Timeline and Library pages keep readable content constraints inside their page body, but no route gets the old global header |
| 2026-06-17 | Existing non-Monitor routes keep their internal layout | Headerless island is a shell migration for Timeline, Agents, Commands, Skills, and Plugins. Their controls, grids, cards, detail panels, and timeline structure should not be redesigned in the same change |
| 2026-06-17 | Collapsed navigation island is a single icon badge | A collapsed mini rail still feels like product chrome. One lucide-react placeholder icon keeps the page quiet now and can be swapped for the brand icon later |
| 2026-06-17 | Use Framer Motion for DOM chrome, not WebGL scene motion | The AI monitor needs motion to feel alive, but the boundary matters: Framer handles island/dialog/route/count-up UI, while R3F/Drei handles Lanyard, particles, 3D text, and scene physics |
| 2026-10-31 | Settings returns as `/explore/settings` (keycap E), not a config admin | Scope is quota master + per-provider switches and appearance only. Provider/theme cards toggle with a top-right check, no white borders; poll interval and intensity stay off the page (env / ⌘K). Menu bar icon switch lives in Appearance as a UI preference, with hide-confirmation recovery (#30/#32). Settings persist to `~/.config/ohmyc/settings.json` with env > file > default resolution and env-override labels |
| 2026-06-19 | Tighten UI motion policy around high-frequency surfaces | Command palette and repeated library interactions should feel immediate; reusable primitives specify exact animated properties, and reduced motion removes transform/scroll/count-up movement |
| 2026-06-20 | Monitor stats use sessions, tokens, and turns | Turns are first-class coding activity signal from Timeline event data. They are more directly useful on the identity surface than last-sync metadata, which may be absent or stale |
| 2026-06-20 | Move navigation island below native macOS traffic lights | The Tauri window now uses native traffic-light controls. A `top: 18px` island collides with that chrome, so desktop expanded/collapsed island states start around 48px and keep content-aligned rhythm |
| 2026-06-20 | Timeline metric toggle uses Radix Tabs semantics | The visual treatment stays compact, but Activity/Tokens now exposes native `tablist`/`tab` semantics and selected state through the shared shadcn/Radix primitive |
| 2026-06-20 | Timeline heatmap fills widened content | The 53-week graph should distribute columns across its card instead of keeping fixed 10px cells centered in a widened layout |
| 2026-06-23 | Introduce five-theme + calm/expressive system; default changes from Monitor to Phosphor Mono | PRODUCT.md anti-references reframed from aesthetic bans to execution failures so the chromatic themes (Amber/Retro/Cyberpunk) can ship. Theme system is CSS-variable-driven with `[data-theme]`/`[data-intensity]` on `<html>`; components already consume shadcn semantic tokens and need zero code changes for color. Fonts self-hosted via `@fontsource` for offline Tauri support |
| 2026-06-23 | Timeline heatmap gets component-level theme tokens | The pixel variants define more than cell colors: panel background/border/radius/shadow, month and day-label color/glow, legend type, cell radius, and Retro corner marks are part of the component grammar. These belong in theme tokens/utilities, not inline React styles |
| 2026-06-23 | Timeline page chrome uses theme-level tokens | The variant screenshots give each theme a distinct page title, controls, select, and stats grammar. Timeline should map those through component-scoped tokens instead of inheriting generic shadcn rounded controls. Retro body copy uses JetBrains Mono from the reference, with Silkscreen reserved for arcade labels and heatmap microcopy |
| 2026-06-23 | Menubar popover gets reusable `--menubar-*` theme tokens | The menubar variants differ in popover tint, title prefix/type, view-switch states, chart glow, KPI typography/color, and footer action. These are reusable theme grammar, not per-component conditionals. Width/height should follow the actual popover container rather than hard-coding the reference HTML's 340px width; the line chart remains a clean sparkline with no visible tick/grid furniture. Cyberpunk keeps interior HUD color/type but drops the hard outer HUD frame because macOS menubar popovers should rely on native popover material |
| 2026-06-24 | Navigation Island: hover-to-expand Stage Manager replaces click-to-expand | Hover is more natural for a floating island. zustand + MotionValue: zustand manages discrete `isHovered`, MotionValue drives continuous animation via `useTransform` (no re-renders). Borderless — page blur creates visual separation. Collapsed state shows first-letter keycaps (M T A S C P) instead of a single icon badge |
| 2026-06-25 | Missing monitor store uses a hidden `/onboard` setup route | When the local monitor store is unavailable, the main app should route to a headerless setup gate instead of rendering a broken or empty Timeline. A `SetupGate` at the app root checks `useSetupStatus` and renders only `OnboardingGate` (no Navigation Island, no command palette) when not ready; `/onboard` is hidden and is not regular navigation chrome. Retry refetches only (installs nothing); no database path is shown. The desktop menubar popover runs its own internal gate (`MenubarOnboard`, a shrunk mini-computer) since the full gate is too large for the 360px popover; "Open OhMyC" opens the main window which runs the full gate. The visual subject uses the `frosted-ivory-lamplit-screen-baked` Atropos computer (screen baked into the shell image, real layered shell/keyboard depth, reduced-motion fallback, low-contrast Letter Glitch ambience) |
| 2026-10-01 | Quota route added under the `Signal` group (`/explore/quota`, keycap `Q`, `g q`) | Subscription quota is live external signal, not a resource library entry, so it sits with Monitor/Timeline rather than Explore. Mockup: `assets/quota-mockup-20261001/index.html` |
| 2026-10-01 | Quota bars reuse the heatmap grayscale ladder plus a pace tick | A single visual grammar for all "how much is used" surfaces: fill brightness rises with usage (`--heat-1`→`--heat-4`), and a 1px tick marks time-elapsed so pace (usage vs. time) reads at a glance without adding chromatic color |
| 2026-10-01 | Menubar popover Quota section: top-3 constrained providers, two-line blocks, account-level windows only | The popover is an early-warning surface: each provider shows every account-level window (name line, then one bar row per window), model-specific windows stay on the main page, and healthy providers collapse into `+ N more healthy` to bound height |
| 2026-10-12 | Quota header Refresh is icon-only with a tooltip; shared `Tooltip` primitive (radix) added | The bordered Refresh button crowded the title row and squeezed the meta text onto two lines; an icon with a hover/focus tooltip keeps the action discoverable without chrome. Tooltip joins the design-system primitives in `components/ui` |
| 2026-10-12 | Token-expired hint is provider-aware: self-renewing CLIs (Kimi ~15-min tokens, Gemini) get a self-healing note instead of "open the CLI" | Read-only polling of lazily-refreshed CLI tokens inevitably surfaces transient expired states; telling the user to act is misleading because the next CLI use renews the token and the next poll recovers on its own |
| 2026-10-12 | Transient quota failures keep last-known bars (dimmed) + stale note instead of an empty state card | CodexBar's pattern: temporary failures keep the previous measurement and its timestamp. An expired token (Kimi flapping) or a rate limit shouldn't erase the numbers; the failure badge and data-age note stay honest |
| 2026-10-14 | Popover quota section includes stale-carrying providers (dimmed), and its header age tracks the shown providers | An early-warning surface must not vanish during a network blip: with ok-only filtering, an all-error cycle hid the entire section even though every provider still had last-known data. Claude's always-fresh `unsupported` snapshots also masked staleness in the header age |
| 2026-10-14 | Quota cache persists to `~/.config/ohmyc/quota-cache.json`; a restart with failing first fetch merges from disk | The stale merge only lived in memory, so a restart during a Kimi/Gemini expired gap (their tokens renew lazily on CLI use) opened on empty state cards. Disk is consulted only when memory is empty |
| 2026-10-16 | Quota gains two aggregates — `AVG` (mean of per-provider billing windows: monthly preferred, else weekly; 5h/daily are rate valves and never average in) and `PEAK` (max across all account windows) — page hero band + popover twin strips | "How much of my total subscription am I consuming" (AVG) and "how close to throttled" (PEAK) are different questions; budget windows keep a stable meaning across days, and the longest-window pick avoids mixing 5h sprints with monthly budgets. Big number = AVG, bar = PEAK; labels uppercase to match the popover's type system |
| 2026-11-26 | Skills gains usage-aware Top 3 cards and a routed detail surface | The list shows the three most-used skills in one `lg:grid-cols-3` row with low-contrast Ghost `01/02/03` ranks and transparent background usage sparklines. Detail lives at `/explore/skills/:skillName?locatorId=…`, keeps content left, and places name/description, a compact trend, recorded uses, and estimated content tokens right; no back button, card wrapper, divider, or text-background mask. Empty and single-point trends stay honest. |
| 2026-11-28 | Skill ranks use the Quiet Ghost variant and cards gain restrained press feedback | Final ranks are upright sans `01/02/03` at 40px, with 28% opacity and 50% for first place; serif/italic and Roman-numeral variants are retired. The whole card scales to 0.98 for 120ms on press, hover treatments apply only to fine pointers, and reduced motion removes scaling while retaining useful opacity/color feedback. |
| 2026-11-29 | Skills Top 3 becomes a leaderboard panel (variant A2); Quiet Ghost card ranks are retired | Three equal cards hid the ranking: use counts sat in 11px chart-overlay text, so the gap between ranks never read. One `rounded-lg` panel with a `// Most used · 12 weeks` header and `N uses across N skills` summary holds three full-width row buttons: sans `01/02/03` rank (22px, quaternary; first row primary at 70%), 28px icon + name + one-line description, share-of-all-recorded-uses bar with `N% of total`, a 148 × 30 pointer-only weekly sparkline with hover readout, and a right-aligned tabular use count. Share hides below `lg`, trend below `sm`. Rows press with a background change, not scale. The keyboard-accessible slider chart stays on the detail page and the library cards. |
| 2026-11-29 | Skills keeps its full library below the Top 3 leaderboard; skill scanning follows symlinked folders | The Top 3 change had replaced the library, so skills outside the top three had no place on the page. It returns under an `All skills · N` mono label (same type as the leaderboard header) as the design mock's full-list cards: every skill including the top three, in registry order, each with its usage chart, paginated at 50 like the mock. The library was also short: the scanner skipped symlinked skill, agent, and command folders, which hid installers that link skills in (gstack, local checkouts). Links are now followed with a real-path visited set against loops, and a resource reached through several roots is listed once at its real location with merged origins. |
| 2026-11-29 | A zero-usage skill chart says `No recorded activity` on its summary line over a dashed zero baseline | The empty chart centered `No recorded activity` under the `Usage · 0 recorded uses` overlay, and the two collided in narrow boxes such as the 320px detail sidebar. One label and an honest zero line read cleanly at any width, which matters now that most library cards have no usage. |
| 2026-11-29 | Skill usage charts draw from the theme accent with a three-step fill | The fill was `--text-primary` fading 15% → 0 under a 55% chart opacity, so it peaked near 8% white and read as flat, and chromatic themes never colored it. Line, fill, dots, and the leaderboard share bar now use `--accent-primary`; the fill steps 28% → 10% → 2% (stops 0 / 60% / 100%) like the popover chart, at a stable 70% chart opacity (the later 95% hover/focus variant was retired on 2026-12-01). No glow, so calm intensity needs no gating. A hardcoded green was considered and rejected: Monitor and Phosphor Mono stay monochrome (2026-04-25), and Amber/Retro/Cyberpunk keep their own accents. |
| 2026-11-29 | The Skills leaderboard gains a share strip (variant A3's proportional bar), and Top 3 counts each skill name once | Rows show which skills lead and each one's share, but not how concentrated usage is overall. Between the leaderboard header and its column labels, a 10px bar splits all recorded uses into the top skills (accent at 92% / 56% / 32% opacity by rank) and a hatched `N others` remainder, with 2px gaps and 4px rounded ends. A legend row (swatch, name, share) and a right-aligned `Top 3 cover N%` follow. Each row's share bar takes its segment's shade so the rows double as the key. Segments with no uses are dropped, and the strip hides when nothing is recorded. Usage is keyed by skill name, so duplicate installs of one name (a plugin copy and a local copy) shared a single count and could fill two Top 3 slots; only the first copy now ranks. |
| 2026-11-29 | Popover `area` plots a 7-day smoothed trend, and a new `bars` preset adds capped daily columns (variants B2/B3) | On a linear 0 → max axis, a few spike days set the scale and ordinary days drew only a few pixels tall, so bursty usage read as a floor line with needles. Smoothing keeps the existing area look and theme tokens for `area`. `bars` keeps day resolution through a 4 × p75 cap with explicit off-scale marking. The existing persisted `area` value adopts the smoothed chart without a migration. |
| 2026-11-30 | Antigravity joins Quota as an opt-in official-CLI provider with two account-level families | Account-safety takes priority over source richness: only `agy -p /usage --output-format json` is used, never OAuth files, internal Google APIs, or language-server probes. Polling defaults off and results coalesce for 15 minutes. Gemini and Claude+GPT are independent account-level pools, not model-specific add-ons, so both remain in the popover and pressure model with compact `G5`/`GW`/`C5`/`CW` tags; other providers' model-specific windows stay excluded. |
| 2026-11-30 | Skills gains an Agent filter that scopes both inventory and recorded usage | `skills.list` already filtered origins, but `timeline.skill_usage` aggregated every `skill_name`, so a Codex-only skill could distort Claude's Top 3, totals, shares, and trends. A compact Agent select now reuses the persisted sources choice; the usage query independently filters `sessions.agent_name`, keeping Top 3, All skills, totals, and every percentage on the same agent scope rather than merely hiding cards. |
| 2026-11-30 | The Skills Agent select becomes Agent tabs with per-agent totals (prototype C) | The native select read as foreign: the open list ignored the theme, and a lone mono label pinned it to the title's top-right corner, away from what it filters. Four prototypes were compared in `~/.gstack/projects/JiangWeixian-claudeui/designs/skills-agent-filter-20261130/index.html` (segmented tabs, labeled menu, agent totals, agent chips). Totals won because the filter doubles as the usage split across agents, which no other surface shows. A radiogroup between the page header and the Top 3 holds `All agents` plus one tab per registered agent: glyph and name, recorded uses, share of all uses, used-skill count, and a 4px bar in the share strip's rank shades (All agents stacks the agents). The active tab takes a 4% white tint and a 2px `--accent-primary` underline; arrow keys move the selection. The tabs stay visible on the empty state so an agent with no skills can be left. Totals come from one usage query per agent with the same cache keys as the page query, so switching tabs reads from cache. The scope stays the shared sources choice. |
| 2026-11-30 | Skills is driven by recorded usage, and All skills becomes activity tiers (prototype B) | The page only showed skills the folder scan found, so most of what sessions reported went missing: on real data 660 of 1,091 recorded uses had no scanned match (152 under `plugin:skill` names, most of the rest committed in session repos such as `mark3/.agents/skills`). Scanning every session repo was measured and rejected: 69 repos and 2,323 `SKILL.md` files added 0.5–1.0 s to a scan that already runs on every Skills load and every detail open. Instead, recorded names drive the Top 3 and the Active/Fading/Dormant tiers, the scan only enriches a matched row (description, glyphs, detail link), and an unmatched row names the project it was last used in, which `timeline.skill_usage` now returns with `lastUsedAt`. Tiers replace the paginated usage cards: about 22 skills per screen instead of 6, an at-a-glance verdict (active, fading, uninstall candidates), and no empty charts. Source grouping (prototype D) was ruled out because folder-based source attribution is unreliable, for example for npx skills installs. |
| 2026-12-01 | Skill rows gain a Source column; the `Not in scanned folders · last used in …` text is removed | Knowing where an installed skill came from is what decides whether to remove it. On real Codex data the sources split into plugins (22), npx skills installs (38), symlinked checkouts such as `~/gstack` (48), plain local folders (11), and project folders (7), plus 48 recorded names not installed for the agent. The scan now returns each skill's real folder and whether it was reached through a symlink, and reads the npx skills lock files (`~/.agents/.skill-lock.json` and the project's `skills-lock.json`), crediting a lock entry only to the copy in that lock's `.agents/skills` folder so a same-named skill elsewhere is not misattributed. A recorded name the scan didn't find shows its last session's project as a faded source and no description; the faded text, dashed icon, and missing link already mark it as not installed. Only the most recent project is shown, so a skill used across repositories names one of them. |
| 2026-12-01 | Skill Source keeps only explicit plugin/global attribution; everything else is Project | Detailed source labels are useful only when their scope is trustworthy. Plugins always name the plugin. Global-scope and global/shared skills retain npx, symlink, or folder details. Project, ambiguous, and unmatched records use the project name (or generic `Project`) instead of presenting a guessed installation source. The scan still returns the richer metadata; this change only simplifies presentation. |
| 2026-12-01 | Every project-based Source reads `Project`, without the project name | Project names varied by checkout (`skill-usage-insights` for an `ohmyc` worktree, `mark3` for a deleted Codex worktree) and only said which repo happened to hold or last use a skill, not where it came from. Project skills, ambiguous scopes, and recorded names the scan didn't find all read `Project`; the last kind stays faded with no link. `timeline.skill_usage` no longer returns `lastProject`, which existed only for these labels. |
| 2026-12-01 | Skills activity-tier headings and summary counts explain themselves on hover and keyboard focus | The four labels are compact but their boundaries and cleanup implications are not self-evident. The existing Tooltip primitive adds a concise definition to each heading and to the matching count in the All skills summary without adding permanent copy or another icon column. Both surfaces are keyboard-focusable and share one explanation map; Never used explicitly says its absence is limited to the selected agent. |
| 2026-12-01 | Sparkline hover keeps its guide line, dot, and brightening; the readout becomes a solid chip and the dot glides between weeks | Probing every sparkline in Chromium and WebKit, in Storybook and the full app shell, found no layout, scroll, or sub-pixel shift (the line moves under 0.01 device px during the fade). The jump was the hover affordances themselves: the readout was bare text floating above the chart, so in 40px tier rows it popped over the row above and its left edge shifted as `1 use` became `12 uses`, and it cleared its text while still fading out; the guide line and dot snapped 8–13px from week to week. The earlier fix removed the dot, guide line, and brightening but kept that readout, so it did not help and is reverted. The readout is now a bordered `--bg-surface` chip above the chart's right edge with a fixed minimum width, tabular digits, and its last value kept while it fades; the guide line and dot stay mounted and move by transform (90ms, none under reduced motion), fading in where the pointer enters. |
| 2026-12-01 | Tier explanations live only on the summary counts; Never used's advice follows the agent tab; Source drops the `Global` fallback and the project lock read | Heading and summary tooltips repeated the same four explanations and added eight tab stops on plain text, and the heading copies restated the rule printed beside each heading, so headings are plain again and the summary keeps four. `Check other agents before uninstalling` was wrong on All agents, where no agent used the skill, so that tab says so instead. A global skill whose folder can't be resolved shows `—` rather than `Global` (titled `Local folder: Global`). With project skills reading `Project`, the project's `skills-lock.json` was read but never shown, so the scan reads only `~/.agents/.skill-lock.json`. |
| 2026-12-01 | Skill charts brighten on hover through `fill-opacity`/`stroke-opacity`, never by animating the chart element's `opacity` | Corrects the sparkline row above: the jump was real. A screen recording of the Tauri window showed the hovered chart's line rising 1px when hover began and dropping back 150ms later, exactly the length of the brightening fade, while the row's text stayed still. WebKit moves an element onto its own compositing layer for an opacity animation and snaps that layer to whole pixels, so a chart at a fractional position shifts for the fade and snaps back when it ends. Headless Playwright WebKit doesn't composite that way, which is why automated probes measured no movement. Paint-only properties never get a layer. Both the sparkline and the detail chart fade their grid, fill, line, and end dot from 70% to 95%; the scrub marker sits outside the faded group at full strength. |
| 2026-12-06 | Auto-update controls live in the command palette | The command palette adds an Updates group for channel selection, update checks, progress, and restart confirmation. This keeps update actions in the palette alongside the existing Settings route. |
| 2026-12-08 | Desktop Assistant Panel: an opt-in, non-activating floating rail (56px) that expands to a signal queue (592px) | Running several agents means losing track of which session is waiting. The rail shows quota and pending approvals per agent at a glance; the queue lists sessions attention-first and jumps back to the original. It is off by default because an always-on-top window over every Space must be chosen, not discovered after an upgrade, and off stops all background work. It never activates OhMyC, so the terminal keeps focus. Unread clears only on a confirmed landing for the clicked turn or by explicit `Mark viewed`, because a failed jump that silently clears unread loses the signal the panel exists to keep. The tray menu stays at two items. |
| 2026-12-11 | Desktop assistant lists open sessions and unresolved signals | Client reports keep open conversations visible, including idle ones. Closed conversations leave the queue once their last client and any pending attention are gone. Timeline keeps the history. |
| 2026-12-11 | Claude Code Agent View supplies open conversations | The assistant polls the supported live session list and displays interactive sessions with a client PID. This keeps idle open conversations visible and removes a row when the last client closes. |
| 2026-12-12 | Working sessions stay visible after switching conversations | A host-reported turn can keep running after its terminal switches to another session. Keep that work visible while the host is tracked, and clear the running signal if the host stays disconnected for 30 seconds. |
| 2026-12-12 | Codex sessions come from hooks and stay listed by recent activity | Codex Desktop's own app-server is private to it, and a second one sees every thread as not loaded, so hooks are the only live signal. A hook is a one-shot process, so presence cannot follow a connection the way OpenCode's does; a time limit since the last report stands in for it. The running limit is long so a real turn is not dropped, and bounded so a lost finish cannot pin a row forever. |
| 2026-12-12 | Queue header drops the status dot, `Local`, and the `Attention first` / `N signals` caption row | They read as unexplained chrome. The panel is always local, the dot never changed, and the sort order and signal count are visible in the rows themselves. |
| 2026-12-13 | Antigravity Desktop returns to a conversation by ID | A project can have several conversations with the same title. Check the selected ID and split focus before recording a view. Keep historical rows in Timeline and never launch a closed app. |
| 2026-12-19 | Optional keystroke feedback below Mini | Show recent keys, committed text or a 60-key US HHKB with blank keycaps. The caption carries the labels so the small keyboard can show position and depth. Reserve space while enabled so typing and fading never move Mini. Input stays in the app and clears on blur or inactivity. |
| 2026-12-14 | Bring the running Antigravity app forward when Accessibility is unavailable | The user can continue in Antigravity without granting access. An app switch cannot confirm which conversation is visible, so the panel keeps the reply unread and leaves focus with the app. |
| 2026-12-19 | Key display follows system appearance | Switch the three transient input styles together as macOS appearance changes. Keep the computer, toolbar, panel and selected app theme unchanged. |
| 2026-12-27 | Mini input appearance can be pinned to Light or Dark | Keep System as the default. Only transient keys, captions and optional mouse clicks change. This preference is independent of Global consent and the app theme. |

## Do's and Don'ts

### Do
- Use Inter Variable with `"cv01", "ss03"` on all text
- Use weight 510 as default emphasis weight
- Build on near-black backgrounds: `#08090a` for pages, `#0f1011` for panels
- Use semi-transparent white borders (`rgba(255,255,255,0.05)` to `rgba(255,255,255,0.08)`)
- Keep button backgrounds nearly transparent: `rgba(255,255,255,0.02)` to `rgba(255,255,255,0.05)`
- Use `#f7f8f8` for primary text — not pure white
- Apply the luminance stacking model: deeper = darker bg, elevated = slightly lighter bg

### Don't
- Don't use pure white (`#ffffff`) as primary text
- Don't use solid colored backgrounds for buttons
- Don't apply chromatic colors in the Monitor theme — it stays pure monochrome. Other themes define their own accent hues via the token contract
- Don't use positive letter-spacing on display text
- Don't use visible/opaque borders on dark backgrounds
- Don't skip the OpenType features (`"cv01", "ss03"`)
- Don't use weight 700 (bold) — maximum is 590
- Don't ship any theme (in either intensity) that fails WCAG AA contrast — chromatic accents must be tuned to pass
- Don't use drop shadows for elevation on dark surfaces
