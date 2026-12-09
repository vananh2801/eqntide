# Tasks

## 1. Shared row geometry and quiet connectors

- [x] 1.1 Unify file/group disclosure, checkbox, icon, and name columns in `batch_rows.rs`, retaining the 24px depth increment and row height from `batch_ui.rs`; verify mixed file/folder siblings and Individual files align in a rendered queue.
- [x] 1.2 Remove row divider strokes and derive 1px neutral guide anchors from shared geometry, retaining `TreeGuide` continuation/termination rules; verify a four-level tree, last siblings, collapsed branches, and a partially scrolled ancestor in Light and Dark captures.
- [x] 1.3 Update focused geometry coverage in the existing batch UI tests for mixed siblings and connector endpoints; run the affected desktop tests and confirm names/statuses remain bounded at 1058 x 570.

## 2. Chevron controls and stateful icons

- [x] 2.1 Replace plus/minus controls with Tabler right/down chevrons inside a transparent 24px square target; verify idle, hover, keyboard focus, tooltip, accessible name, and pointer/keyboard activation without changing selections.
- [x] 2.2 Render `folder` / `folder-open` by expansion state and `file` for every document through the existing 16px DPI-aware cache; verify expanded/collapsed groups and standalone documents in both themes, including fractional display scale.
- [x] 2.3 Update affected text-button locators and interaction coverage to use stable control identification; run focused desktop tests confirming expansion remains enabled during conversion and tri-state checkbox selection still includes collapsed descendants.

## 3. Row hover feedback

- [x] 3.1 Paint subtle neutral row hover backgrounds behind guides and content, bounded by the queue viewport and without a whole-row click action; inspect hover over labels, empty row space, and child controls in both themes and confirm no layout shift or obscured content.
- [x] 3.2 Extend existing UI coverage only where needed to confirm hover/noninteractive row clicks do not mutate selection or expansion and child controls retain their actions; run the affected desktop tests.

## 4. Integration and visual acceptance

- [x] 4.1 Extend the existing software capture fixture with a deep mixed hierarchy, collapsed and partial-selection groups, and long names; run with `EQNTIDE_BATCH_CAPTURE=1`, inspect the generated images at minimum and wider widths across Light/Dark and Solid/Image backgrounds, and verify the spec scenarios including retained output/Details actions and status alignment.
- [x] 4.2 Read and follow `.agents/skills/eqntide-precommit/SKILL.md`; verify zero warnings with `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.

## 5. User-provided Tabler artwork

- [x] 5.1 Use the provided `chevron-right.svg` and `chevron-down.svg` directly through the DPI-aware icon cache, remove the unused rotation helper, and verify expanded/collapsed batch controls with the focused tree tests and rendered captures.
- [x] 5.2 Review the follow-up with the precommit skill and verify all four required workspace checks plus strict OpenSpec validation pass without warnings.

## 6. Disclosure focus regression

- [x] 6.1 Clear disclosure focus after pointer activation, retain keyboard focus feedback, and verify that click followed by pointer leave removes the control fill and outline while Enter still toggles the focused folder.
- [x] 6.2 Review the fix with the precommit skill and pass all four required workspace checks and strict OpenSpec validation without warnings.

## 7. Uniform icon grid and SVG selection indicators

- [x] 7.1 Place chevron, checkbox, and folder/file artwork in consecutive fixed 24px slots with centered 16px icons, matching the 24px tree indentation; verify equal center spacing, same-depth alignment, and parent/child column alignment at 100% and 125% scale.
- [x] 7.2 Use the supplied `square` and `square-check` SVGs for batch selection controls, retaining a centered dash for partial groups, accessibility, keyboard activation, disabled states, and descendant selection; verify focused batch interaction tests.
- [x] 7.3 Inspect updated software captures across themes/backgrounds and pass the four required workspace checks and strict OpenSpec validation without warnings.

## 8. Provided partial-selection artwork

- [x] 8.1 Use the supplied `square-minus.svg` for partial selections, remove the separately painted dash, and verify selection-state SVGs and accent tinting with focused batch tests.
- [x] 8.2 Verify the rendered partial-selection icon and pass all four required workspace checks and strict OpenSpec validation without warnings.

## 9. Inset and uniform icon hover surfaces

- [x] 9.1 Inset tree controls and guide anchors by 8px inside the row hover surface, and apply the same 24px square hover background to chevrons, checkboxes, and folder/file icons without adding row or decorative-icon actions; verify geometry and pointer behavior across themes and scales.
- [x] 9.2 Inspect hovered-icon software captures and pass all four required workspace checks and strict OpenSpec validation without warnings.
