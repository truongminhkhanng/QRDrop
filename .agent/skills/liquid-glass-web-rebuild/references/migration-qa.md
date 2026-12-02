# Migration and verification playbook

## Baseline and coverage
Create a route matrix from actual source, not hypothetical screens:
`route/template | role | shared components | original interactions | before screenshot | after screenshot | status | notes`.
Record old build/test failures before changes. For large sites, group routes by shared template but smoke-test representative routes and each unique layout/critical flow. Distinguish checked, unverified and not applicable.

## Checks
- Run repository-provided scripts using its detected package manager or build system. Do not install a different toolchain merely to style. Use existing test infrastructure; add targeted regression tests when practical. Never use production credentials or modify real customer data for testing.
- Browser sizes: suggested widths 360, 390, 768, 1024, 1440; include zoom 200%, keyboard only, touch, reduced motion, and supported browsers. Test narrow and long content, scroll, focus, sticky layout, overflow, popover placement, sidebar collapse and active routes. Check light mode if already present and opaque fallback without backdrop-filter.
- Test real navigation, deep links, back/forward, forms, validation, auth and permission gating, search, pagination, sorting, filters, dialogs, submissions, error/loading/empty states, language switching and integrations when present. Compare request contracts without revealing secrets. Use mocks or safe test accounts for mutations.
- Public SEO: compare HTTP status, indexability, titles, meta descriptions, canonical, headings, schema, crawlable links, alt text, SSR/static output and analytics/consent events. Do not inject fake structured data or introduce new client-only rendering solely for appearance.
- Accessibility: check accessible names, heading order, focus order, focus restoration, keyboard actions, contrast against actual composited background, reduced motion, forced colors where practical. Automated checks complement but do not replace manual inspection.
- Performance: compare similar runs in the same environment, record LCP/CLS/INP when measurable (lab proxies must be labeled), bundle delta, scroll/animation responsiveness and GPU impact where tooling exists. LCP <=2.5s, INP <=200ms, CLS <=0.1 are field targets at p75, not guaranteed or a substitute for baseline. Avoid animating blur; avoid nested or full-viewport dynamic blur. Prefer static backdrop and limit composited layers. If performance regresses, simplify material before adding libraries. Never fabricate Lighthouse scores or claim field INP from a synthetic run.
- Visual: compare before/after screenshots and the reference. Check that glass is readable, rim subtle, curve decorative, layout consistent and navigation works at every tested width. Verify no copied logos or placeholder content.

## Handoff format
1. Summary and architecture changes.
2. Route matrix with changed, tested, unverified, and not applicable states.
3. Files and new dependencies (why, if any).
4. Actual commands run and outcomes; baseline vs new issues.
5. Visual/performance/accessibility evidence and limitations.
6. Rollback: identify your patch/commits or exact changes; do not use destructive reset; preserve unrelated user work.

Do not deploy, push, or commit unless explicitly authorized or mandated by the applicable repo workflow.
