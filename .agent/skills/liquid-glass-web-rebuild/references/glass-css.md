# Optional CSS starting point
Adapt to existing CSS architecture. This is a conceptual starter, not verified against the target project. Keep decorative layers pointer-transparent and do not apply opacity to containers with text. The fallback is solid; blur is not true refraction.

```css
:root {
  --lg-bg: #101114;
  --lg-surface: #202228;
  --lg-fg: #f4f5f7;
  --lg-muted: #b9bdc7;
  --lg-rim: rgb(255 255 255 / .20);
  --lg-radius: 22px;
  --lg-blur: 16px;
  --lg-motion: 240ms;
}
.lg-panel {
  position: relative;
  color: var(--lg-fg);
  background: var(--lg-surface);
  border: 1px solid var(--lg-rim);
  border-radius: var(--lg-radius);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / .16), 0 12px 36px rgb(0 0 0 / .24);
}
@supports ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px))) {
  .lg-panel[data-material="prominent"] {
    background: linear-gradient(145deg, rgb(55 57 64 / .82), rgb(25 26 30 / .86));
    -webkit-backdrop-filter: blur(var(--lg-blur));
    backdrop-filter: blur(var(--lg-blur));
  }
}
.lg-sidebar {
  inline-size: 256px;
  flex: 0 0 auto;
  transition: inline-size var(--lg-motion) ease-out;
}
.lg-sidebar[data-collapsed="true"] { inline-size: 72px; }
.lg-sidebar::before {
  content: "";
  position: absolute;
  inset: 5px 2px 5px auto;
  inline-size: 5px;
  border-inline-end: 1px solid rgb(255 255 255 / .32);
  border-radius: 55% 75% 75% 55% / 10% 50% 50% 10%;
  pointer-events: none;
}
.lg-nav-item[aria-current="page"] {
  background: rgb(255 255 255 / .12);
  box-shadow: inset 2px 0 0 currentColor;
}
.lg-panel :focus-visible { outline: 2px solid currentColor; outline-offset: 3px; }
@media (prefers-reduced-motion: reduce) {
  .lg-sidebar, .lg-panel, .lg-nav-item { transition: none; animation: none; }
}
@media (prefers-reduced-transparency: reduce) {
  .lg-panel[data-material="prominent"] {
    background: var(--lg-surface);
    -webkit-backdrop-filter: none;
    backdrop-filter: none;
  }
}
@media (forced-colors: active) {
  .lg-panel[data-material="prominent"] {
    background: Canvas; color: CanvasText; border-color: CanvasText;
    -webkit-backdrop-filter: none; backdrop-filter: none; box-shadow: none;
  }
}
```

Mobile drawer, semantics, state, popover positioning and navigation handlers belong in the existing application, not this CSS fragment. If a stronger curved silhouette is desired, build a decorative SVG contour on a separate layer and verify cross-browser rendering. Use SVG filters/shaders only for an explicitly justified effect with fallback and measured impact.

References (implementation details):
- https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/backdrop-filter
- https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/%40media/prefers-reduced-motion
