# Design

## Context

See proposal.md for motivation. `batch_ui.rs` virtualizes the queue at a fixed row height with a 24px depth increment. Before this change, `batch_rows.rs` painted dividers and 1.25px connectors, rendered filled text disclosure buttons, and used different file/folder spacing. `TreeGuide` already describes ancestor continuation and last siblings. The icon cache bundles `folder`, `folder-open`, and `file` SVGs. Use the supplied `chevron-right`, `chevron-down`, `square`, `square-check`, and `square-minus` SVGs; unused caret and square-framed alternatives are removed.

A design is useful here to resolve shared geometry, paint ordering, and interaction boundaries before changing the row renderer. Existing software capture tests cover themes and backgrounds but use a shallow fixture; the supplied screenshot demonstrates a deeper tree.

## Goals / Non-Goals

**Goals:** Keep a single source of row geometry for controls and guide anchors; render hover chrome behind content; reuse existing icon resources and virtualized tree guides.

**Non-Goals:** Introduce a second row selection model, whole-row click actions, a tree model rewrite, a new icon library, or changes to conversion state.

## Decisions

### Share columns between group and document rows

Keep the existing 24px depth increment and current row height. Inset all icon slots and guide anchors by 8px inside the unchanged row rectangle so the first hover square does not meet the row background edge. Both row kinds reserve consecutive 24px square slots for disclosure, checkbox, and folder/file artwork, each centered at 16px. No automatic item spacing is inserted between these slots, so their center-to-center distance matches the 24px depth increment: a child disclosure aligns with its parent checkbox, and a child checkbox aligns with its parent folder icon. Keep the shared small gap after the final slot before the name. Files leave the disclosure slot empty rather than adding a separate file-only offset. Group headers, including Individual files, follow the group layout. Derive connector centers and branch endpoints from this geometry instead of retaining the current independent offsets of 10px, 11px, and 30px.

This fixes alignment without increasing row density or reducing interaction targets. Reducing indentation to 20px would reclaim some deep-tree width but is unnecessary for this scope.

### Retain guides and remove divider painting

Continue using `compute_tree_guides`; preserve ancestor continuity and last-sibling termination while scrolling. Remove only row-wide divider painting, not the short horizontal tree branches. Use a 1px logical stroke derived from neutral `border_hover` with reduced intensity; use `border_hover.gamma_multiply(0.5)` for the local guide color without changing the global border token.

Removing all guides was considered, but the screenshot's deep nesting benefits from always-visible ancestry. Accent-colored or hover-only guides would compete with checkboxes or hide useful structure.

### Reuse simple SVGs and provide explicit disclosure feedback

Render the user-provided `chevron-right` or `chevron-down` SVG directly inside a transparent, borderless 24px square button. Dedicated artwork removes the need for a rotation helper. Filled carets and square-framed chevrons add visual weight, so use the plain outline pair. Use the existing DPI-aware cache and 16px artwork size; use neutral hover fill and a visible keyboard-focus treatment within existing control styling. Give the control a state-aware accessible name and tooltip. Keep its identity stable across expansion changes. Pointer activation surrenders disclosure focus so the hover fill clears when the pointer leaves; keyboard navigation retains focus and its visible treatment across expansion changes.

Use `folder` when collapsed, `folder-open` when expanded, and `file` for all document rows. Retain neutral icon tint above the contrast of the guides. Batch checkboxes use the user-provided `square` and `square-check` SVGs through the same icon cache, and the user-provided `square-minus` SVG for partial groups. Allocate one fixed 24px click target and preserve checkbox role, selection state, keyboard activation, disabled editing, and active-accent tinting. The DOCX-lettered icon was rejected for queue rows because its detail is hard to read at 16px; other navigation icons are unaffected.

### Treat row hover as visual feedback only

Allocate the bounded row rectangle and paint a subtle theme-derived neutral hover fill before guides and content. Reserve the paint layer before laying out controls if their final rectangle is known only afterward. Do not overlay a filled shape after rendering text or icons. Limit hover to the visible scroll viewport, keeping foreground and control feedback legible on image backgrounds.

Chevron, checkbox, and decorative folder/file slots all use the same 24px square hover fill and shared corner radius. Decorative icon slots remain hover-only. Hover does not capture clicks or focus. Only the disclosure control changes expansion, and only checkboxes change the selected subset. Expansion stays available during active conversion, as required by the existing batch spec.

## Risks / Trade-offs

- Faint guides can disappear against a translucent card or Light background -> compare Light/Dark and Solid/Image captures; tune the local neutral intensity without making guides brighter than icons.
- New geometry can disconnect branches or crowd controls -> inspect a four-level fixture with mixed siblings, collapsed groups, last siblings, and partially scrolled ancestors.
- Replacing text buttons can break text-based UI test locators -> use stable widget IDs or accessible action metadata and preserve keyboard activation coverage.
- Row hover can obscure content or block controls -> paint behind content and avoid an interactive whole-row overlay.
- Deep paths still consume horizontal space -> retain bounded filename/status areas, truncation, and full-path tooltips.

## Migration Plan

No persisted data or API migration is needed. Apply the row rendering changes and focused UI verification together. Rollback consists of reverting those rendering and test changes; queue and conversion state remain compatible.
