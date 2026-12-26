# Appearance

Users change the theme in Settings or the command palette and keep their selection after reloading the page.

## Sub-features

- `appearance-amber` selects a theme card.
- `appearance-retro` and `appearance-cyberpunk` select themes with both palette shortcuts.
- `appearance-phosphor` opens the palette from the rail.

## How to get to it (user POV)

- Open Settings and choose a card under Appearance.
- Open the palette with Command K, Control K or the rail's Command button and choose a theme.

## Driving it with Playwright

Preconditions:

- Run `.agents/skills/verify-ohmyc/ui.mjs appearance`. Use `/explore/settings?scenario=ready` in a fresh context with local storage enabled.

- **Card.** Click test ID `theme-card-amber` for Amber CRT. Expect `amber`.
- **Command K.** Press `Meta+k`, search for `Retro Wave` and choose `Theme: Retro Wave`. Expect `retro`.
- **Control K.** Press `Control+k`, search for `Cyberpunk` and choose `Theme: Cyberpunk`. Expect `cyberpunk`.
- **Rail.** Hover `Primary` and click the Command button. Search for `Phosphor Mono` and choose `Theme: Phosphor Mono`. Expect `phosphor`.
- **Proof.** After every choice require the theme ID in `html[data-theme]` and the `theme` property of `ohmyc-theme` in local storage. Reload, check the DOM theme and selected card's `aria-pressed="true"`. Compare `appearance.zip` and the four `appearance-*.txt` and PNG pairs.

## Gotchas

- A native `OHMYC_THEME` override disables theme changes. The browser fixture leaves it unset.
- Use one browser context throughout this journey. Clearing storage between selection and reload invalidates the proof.
- The ready fixture exercises local persistence. A native settings write or a desktop restart needs separate verification.
