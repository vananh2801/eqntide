# Design

## Context

See `proposal.md` for motivation and the delta spec for observable behavior.

`app/events.rs::request_render` injects synthetic square glyphs into a render-only copy of empty nodes. An empty `<math/>`, `<mtd/>`, or `<msqrt/>` receives a synthetic child; other eligible empty slots become synthetic tokens. Their rendered `HitRegion`s are collected as `Rendered::placeholders`.

`canvas/selection.rs::placeholder_region` already maps an editor path to either the same placeholder path or its synthetic child. However, `structural.rs::is_placeholder_node` and `selection.rs::resolve_caret_x` exclude the editor root. `geometry.rs::caret_rect` consequently uses a normal row caret for the initially empty root. Normal carets use `0.85em` ascent and `0.20em` descent, with separate interior-accent fitting and outside-accent expansion. These rules also appear in existing tests and the main canvas spec.

## Goals / Non-Goals

**Goals:**
- Derive caret bounds from the same placeholder geometry that the user sees.
- Reuse true insertion baselines, math-style scaling, and existing canonical caret positions.
- Keep caret geometry calculations cheap during painting, navigation, and blinking.

**Non-Goals:**
- Changing document trees, placeholder appearance, or renderer layout of equations.
- Changing selection highlight dimensions, horizontal navigation, deletion semantics, or hit-testing destinations.
- Restyling the LaTeX source editor, text-mode insertion caret, IME preedit, focus, or blink behavior.

## Decisions

### 1. Resolve actual placeholder geometry before normal caret geometry

Classify an active empty node by its editable empty state and its associated rendered placeholder, allowing the root as well as structural slots. Use the existing exact-path/synthetic-child mapping rather than equating every empty node with a visible placeholder. Keep literal user-entered `□` tokens distinct from injected placeholders.

For an actual slot, resolve its placeholder before requiring a generic hit region. Use the slot's own bounds for the caret, using a small inward placement (up to 3.5 DIP horizontally and 12% of the actual box height at each vertical end), clamped to keep the entire 1 DIP stroke and endpoints inside tiny boxes. Minimum-height rules must never exceed the available slot interior. Use one shared horizontal-inset calculation for painting and navigation geometry.

Alternative: remove only the root exclusion. That fixes startup but leaves duplicated coordinate rules and the separate standalone-caret problem.

### 2. Measure a hypothetical placeholder for standalone math carets

Use the existing renderer font-metrics API with the same square glyph, font face, effective em, and optical style as the synthetic `mi` placeholder renderer. Obtain ascent and descent relative to its baseline, then translate those offsets to the active insertion baseline. In equation points, standalone bounds are `baseline - placeholder_ascent` through `baseline + placeholder_descent`. Convert to screen coordinates once using canvas scale; retain the 1 DIP caret width.

Cache measurements separately for the effective Display/Text, Script, and ScriptScript sizes and relevant font attributes so painting and caret movement do not rasterize or repeatedly lay out reference equations. Measure at each actual style size, including its optical alternate: scaling a normal-size measurement introduces differences from the renderer's rounded glyph bounds. Verify the measured band against actual placeholder `HitRegion` bounds, including inherited style and script scaling. Keep the implementation desktop-local using existing renderer APIs; a new public renderer API or dependency is unnecessary.

Share the active Display/Text/Script/ScriptScript traversal with `caret_font_pt` and retain the established hit-region baseline selection. Mirror the renderer's current handling of `mstyle`: it honors `displaystyle` but ignores explicit `scriptlevel`, so the caret must not independently shrink for that unsupported attribute. Preserve `resolve_caret_x`, sibling fallback, and selection-edge snapping for standalone carets. A hypothetical placeholder is a measurement reference only: do not insert it into the editor, current preview, exports, or undo history.

Alternative: tune the current `0.85/0.20` constants. This would still leave the caret independent of the actual placeholder metrics and would not guarantee matching vertical endpoints.

### 3. Remove outside expansion and retain interior decoration clearance

Apply the placeholder band to flat math input and exterior structure boundaries. Remove expansion to the full bounds of adjacent accents and remove helpers/types only if they become unused. Interior accent-base rows use the full shared base HitRegion, with 6% of its height removed at each end. This yields a centered caret at 88% of the actual content height, shared across tokens and offsets. Recompute from the current render whenever content changes, then retain clearance from over/under decorations. Descending into a nested fraction, script, or other structure leaves that outer base-row context and uses local slot geometry. The 88% rule covers content rows inside decorative hats, tildes, vectors, dots, overlines, underlines, and over/under braces, including combined decorations. Operator limits and extensible-arrow labels keep their local insertion-style geometry. Actual empty slots, including empty accented bases, always use the centered 76% visible-placeholder rule.

Text-mode insertion rendering remains on its existing path. Selection highlights retain their current geometry; only the caret's horizontal alignment to the active selection edge is shared. Replace old tests asserting fixed ratios, outside-accent expansion, or mandatory baseline straddling with renderer-reference assertions where those expectations conflict with the new band.

### 4. Validate against independent rendered references

Use rendered placeholder regions as the test oracle rather than copying the production caret formula. Compare exterior carets to a reference placeholder translated to the target row baseline; this avoids changing fraction or radical layout by actually inserting an extra node beside the tested structure. Use tolerance for floating-point conversion and pixel rounding, while asserting full containment for actual slots.

Cover empty-root and wrapped-row startup/loading, delete/cut/source clearing, undo/redo, slot entry by click and keyboard, ordinary tokens, tall structures, nested math styles, and accent clearance. Retain canonical-stop, sibling fallback, selection alignment, typing destination, and OMML/MTEF roundtrip checks. Exercise low/default/high Zoom and fractional display scale, plus unchanged canvas dimensions after output Font size changes.

## Risks / Trade-offs

- Measuring a glyph differently from the displayed synthetic slot could introduce a small offset → compare the measurement to rendered placeholder regions across styles before adopting it.
- Root or wrapper hit regions can inherit a descendant baseline → retain and exercise the wrapped-fraction baseline and roundtrip regressions.
- Fixed screen-space insets and minimum heights can overflow small boxes → clamp after scaling and explicitly test minimum Zoom with script slots.
- Existing geometry consumers include selection, vertical navigation, and the mode popup → retain their existing behavioral tests and verify the popup anchors to the resulting caret without changing its lifetime or placement policy.
- Removing outside-accent expansion intentionally changes established behavior → replace the full affected requirement block in the delta, including all retained scenarios, and update conflicting tests.

## Migration Plan

This is a desktop presentation change with no data migration or new settings. Implement the geometry helpers and callers, update regression coverage, then visually inspect the two supplied examples and the structural matrix in Light and Dark modes. Revert the geometry change to roll back; saved equations remain compatible.
