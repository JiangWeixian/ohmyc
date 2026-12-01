---
name: visual-runtime-debugging
description: Diagnose UI glitches where elements jump, shift, flicker, or differ between Chromium, WebKit, Tauri, Electron, or real devices. Use when DOM geometry looks unchanged but pixels move, when hover or opacity transitions cause a visual jump, or when a visual bug cannot be reproduced in another browser. Covers runtime-matched reproduction, layout vs paint vs compositing, timeline evidence, SVG paint-opacity alternatives, and honest verification.
---

# Visual Runtime Debugging

Find the rendering mechanism behind a visual symptom before changing code. Preserve the intended interaction unless evidence proves that interaction is the defect.

For frame-budget and general animation-performance work, also read `animation-performance`. This skill is for correctness: movement, flicker, and browser-specific rendering differences.

## Non-negotiables

1. **Reproduce in the user's runtime.** A different browser, shell, device scale, or viewport is a different investigation.
2. **Do not delete behavior to hide uncertainty.** Remove a feature only when evidence identifies it as the root cause and the removal is the requested outcome.
3. **Do not claim a fix from unrelated green tests.** Verification must cover the original symptom, in the original environment.
4. **Do not treat no-reproduction elsewhere as disproof.** It means the next probe must match the real artifact more closely.

## 1. Match the real artifact first

Record before probing:

- App shell: browser, Tauri, Electron, WebView, native runtime.
- Browser engine: Chromium, WebKit, Firefox.
- Viewport, device pixel ratio, page zoom, theme, reduced-motion setting.
- Exact route, element, pointer or keyboard action, and whether the window is focused.
- The animation duration and whether the symptom appears at start, during, end, or exit.

Use the real app when the symptom appears there. Storybook, headless tests, and mock pages are useful for isolating behavior, but they cannot disprove a rendering issue in the real shell.

## 2. Capture evidence at the rendering layer

Start with a recording or before/after screenshots. Include a stationary sibling or text row as a reference.

Measure only what each tool can prove:

| Evidence | What it can prove | What it cannot rule out |
| --- | --- | --- |
| DOM `getBoundingClientRect()` | Layout geometry changed | Compositor pixel snapping or paint artifacts |
| Computed styles | A CSS property changed | How the engine composites that change |
| Screenshots / video | Visible position, brightness, timing, and pixel shifts | The underlying cause by itself |
| Engine-specific run | Behavior in that engine | Identical behavior in another engine |

Slow the animation or inspect individual frames. Match the symptom to the exact property and interval, such as a one-pixel shift that exists only for the duration of an opacity fade.

## 3. Classify the mechanism

| Layer | Typical evidence | Investigation |
| --- | --- | --- |
| Layout | Element bounds, row height, siblings, or document flow change | Inspect display, position, margin, padding, flex/grid tracks, absolute positioning, transforms |
| Paint | Color, stroke, shadow, fill, anti-aliasing, or brightness changes | Inspect color and paint-opacity, SVG attributes, stroke widths, filters, redraw behavior |
| Composite | DOM geometry stays fixed while a layer moves or snaps to pixels | Inspect element `opacity`, `transform`, `filter`, `will-change`, layer promotion, GPU and engine differences |

Do not confuse an active marker or tooltip appearing with a chart changing coordinates. Compare the original paths and their pixels separately from the hover affordances.

## 4. Treat SVG and opacity as a targeted branch

When recording shows that an element `opacity` transition promotes a layer and causes pixel snapping, prefer paint-only opacity on the SVG's inner group:

```css
/* Potential layer promotion: use only when this is not the observed problem. */
.chart {
  opacity: 0.7;
  transition: opacity 150ms ease-out;
}
.chart:hover {
  opacity: 0.95;
}

/* Paint the same visual change without changing the chart element's opacity. */
.chart .paint {
  fill-opacity: 0.7;
  stroke-opacity: 0.7;
  transition: fill-opacity 150ms ease-out, stroke-opacity 150ms ease-out;
}
.chart:hover .paint {
  fill-opacity: 0.95;
  stroke-opacity: 0.95;
}
```

Keep scrub markers or other full-strength overlays outside the faded paint group. Preserve `prefers-reduced-motion` behavior.

This is a conditional fix for a proven compositing issue, not a blanket ban on `opacity` or `will-change`. Do not add `will-change` speculatively; it can create the very layer whose behavior is being investigated.

## 5. Fix without losing the interaction

Choose the smallest change that addresses the proven mechanism:

- Layout bug: fix the sizing or positioning rule.
- Paint bug: change the paint property or SVG attribute.
- Composite bug: avoid the unintended promotion or change how the visual effect is painted.
- Marker snap: keep the marker mounted and move it with `transform`, or simplify the marker only if the product allows it.

Do not replace a failing implementation with tests that merely forbid that implementation. Regression tests must assert the user-visible outcome and, where the engine matters, run in that engine or include a real-app visual check.

## 6. Verify and report honestly

Before claiming completion:

- Repeat the original action in the original app and engine.
- Confirm the chart, text, siblings, and layout remain in the intended positions.
- Verify the intended hover/readout/marker behavior still exists.
- Run relevant automated tests, but do not use them as a substitute for the real visual check.

Report in this order:

1. **Root cause:** the proven mechanism, not just the changed property.
2. **Evidence:** recording, measurements, logs, or tests that establish it.
3. **Fix:** the smallest implementation change and why it addresses that mechanism.
4. **Verified:** the exact runtime and scenario exercised.
5. **Unverified:** any engine, viewport, or interaction not checked.

If the real scenario was not exercised, say only what changed and which tests passed. Do not say the visual bug is fixed.

## Anti-patterns

- Removing markers, guides, or animations because their root cause is unknown.
- Declaring a user-visible issue imaginary because headless tests cannot reproduce it.
- Treating identical DOM bounds as proof of identical pixels.
- Adding `will-change`, transforms, or more animation on top of an unproven hypothesis.
- Making several visual changes at once and then claiming whichever improvement appears confirms the root cause.
