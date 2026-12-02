# Visual system and component contract

## Art direction
The supplied clip depicts grayscale curved background forms behind a narrow/expanded transparent navigation panel, subtle luminous borders, profile block, menu groups and an active/hover row. Use a near-black graphite backdrop with soft silver tonal shapes. Use a single restrained accent derived from the site's brand. Use original assets and avoid distracting patterned backgrounds behind reading content.

## Suggested starting tokens (not measured from the video)
- Background #101114; secondary backdrop #191b20; opaque surface #202228; foreground #f4f5f7; muted #b9bdc7. Confirm actual rendered contrast after compositing. Maintain semantic success, warning, danger colors.
- Glass fill: white 6–12% over dark base for decorative surfaces, stronger dark fill for functional controls. Border: white 12–24%; thin top-edge highlight; soft inset and outer shadow. Blur 12–20px on a limited number of surfaces; fallback opaque.
- Spacing scale: 4, 8, 12, 16, 20, 24, 32, 48px. Radius: 10–14px controls, 16–22px cards, 22–28px shell and floating surfaces. Adapt to existing density.
- Font: existing brand font or system sans stack; do not download or bundle Apple's proprietary fonts. Body 14–16px starting point, headings sized by hierarchy, numeric data tabular where useful. Use readable line-height.
- Motion: 120ms feedback, 180ms hover/popover, 240–280ms navigation transition; ease-out or restrained spring if already supported. Reduced-motion removes nonessential motion.
- Layers: backdrop, content, shell, popovers, modal, toast; use existing z-index conventions and keep overlays above blurred ancestors or portal when needed.

## Curved navigation
Desktop: start with expanded width 240–272px and collapsed width 64–76px; floating shell inset 12–20px; shell follows available viewport height with scrollable inner content. A shallow curve on the side rim may use a decorative SVG path or CSS shape; do not clip focus rings, menu flyouts or hit targets. Keep text and icons undistorted. Add a subtle rim highlight, dark glass fill, compact group labels and pill-like active row. Selected route must have a non-color indicator and aria-current=page. Icon-only mode retains accessible names and keyboard-visible tooltips; expand/collapse is a real button with aria-expanded. Avoid hover-only controls. Mobile: use existing navigation model or modal drawer with focus containment, escape and focus restoration. Ensure touch targets preferably 44px or larger where space permits.

## Other surfaces
| Component | Direction |
|---|---|
| Header / toolbar | Subtle glass, crisp labels, clear action priority |
| Button | Primary solid or luminous accent; secondary glass; destructive distinct |
| Cards | Opaque/subtle glass for data; pronounced glass only on selected focal surfaces |
| Forms | Stable, high-contrast fill, persistent labels, helper and inline errors |
| Tables | Mostly opaque, legible headers and rows, responsive scrolling |
| Modal / drawer | Stronger opacity, clear overlay, focus management |
| Dropdown / popover | Elevated material, unclipped placement, keyboard navigation |
| Toast / badge | Compact semantic colors and readable text |
| Public content | Semantic layout, readable line length, original content and links |
| Loading / empty / error | Preserve actual state and recovery actions; restrained animation |

Use actual contrast testing, not palette assumptions. Aim for WCAG AA (4.5:1 normal text, 3:1 large text and relevant UI boundaries/indicators); distinguish selection and errors without relying solely on color. Provide visible focus and appropriate accessible names. Support theme/forced colors and browser fallback where applicable.
