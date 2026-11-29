# Proposal

## Why

Typing plain parentheses such as `sigma f(x_n` followed by `ArrowRight` and `)` (or clicking the empty canvas to the right of an in-progress formula before typing `)`) can cause the closing `)` to stretch to the full height of the preceding summation (`∑`) instead of matching `(`. Two separate bugs interact to produce this inconsistent behavior: the layout engine stretches non-fence plain delimiters (even unmatched ones) across all preceding row siblings, and the editor/canvas caret routing jumps out of plain `<mrow>` wrappers to `<math>` or wraps mid-token splits in hidden `<mrow>` elements.

## What Changes

- **Distinguish explicit stretchy fences (`\left...\right`) from plain typed delimiters (`(...)`) in layout**:
  - Track `stretchy` attributes on `<mo>` delimiter atoms in `Layout::atoms_mo` so only explicit fences (`stretchy="true"` or `form="prefix" | "postfix"`) stretch vertically, while plain typed delimiters (no `stretchy="true"`) and `stretchy="false"` delimiters (such as MTEF non-fence parentheses) stay at natural glyph size.
  - Preserve lone `{` / `}` stretching adjacent to `<mtable>` for system-of-equations and matrix layouts.
- **Keep horizontal caret movement, canvas right-edge clicks, and mid-token splits inside plain `<mrow>` containers**:
  - Update canonical stop preference in `eqntide-editor` so `ArrowRight` / `ArrowLeft` exits structural slots (`msub`, `mfrac`, explicit fence `<mrow>`, etc.) into the immediately enclosing row instead of skipping past plain `<mrow>` wrappers to `<math>`.
  - Update `Editor::splice` so splitting a token in the middle (`0 < offset < char_len`) splices the split tokens directly into the enclosing container when that parent is already a row (`is_row()`), only wrapping in a new `<mrow>` when the parent is a fixed-arity container.
  - Update `App::hit_test_caret` when clicking empty canvas space to the right of the formula so the caret lands at the end of the deepest trailing non-fence row rather than jumping out of plain `<mrow>` wrappers (while still exiting closed fence `<mrow>`s).
- **Support `\left` fence completion on canvas and validate balanced `\left`/`\right` fences**:
  - Add all `\left...` fence template commands to `catalog::COMMANDS`, prioritize them in `commands::suggestions` when prefixed with `left` (with a scrollable suggestion list in `draw_command_popup`), keep fence suggestions active on prefixes like `\left(`, and place the caret inside the inner placeholder on `Enter`.
  - Validate `\left`, `\right`, and `\middle` delimiter balance and delimiter tokens in `commands::validate_desktop_latex` across both `LaTeX source` and the canvas command popup.

## Capabilities

### New Capabilities

### Modified Capabilities
- `math-box-layout`: Require delimiter stretching to distinguish explicit stretchy fences (`\left...\right`, `stretchy="true"`, or `form="prefix" | "postfix"`) and table-adjacent braces from plain typed or `stretchy="false"` delimiters.
- `desktop-canvas-editing`: Require caret navigation (`ArrowRight`), empty-canvas trailing clicks, and mid-token text/symbol insertion to stay in the active baseline row instead of jumping outside or creating unnecessary `<mrow>` wrappers.
- `desktop-latex-typing`: Require `\left` command-popup completion across all fence types (focusing the inner placeholder on `Enter`) and unified validation rejecting unclosed `\left` or unmatched `\right`/`\middle` across both canvas and `LaTeX source`.

## Impact

- `src/render/layout/mod.rs`, `src/render/layout/row.rs`, `src/render/layout/fence.rs`: `Atom` stretchability tracking and `stretch_delims` filtering.
- `crates/eqntide-editor/src/stops.rs`, `crates/eqntide-editor/src/editing.rs`, `crates/eqntide-editor/src/tests.rs`: `StopKind::Row` depth preference and `Editor::splice` row-preserving token splitting.
- `src/catalog/mod.rs`, `desktop/src/commands.rs`, `desktop/src/app/keyboard.rs`, `desktop/src/app/canvas.rs`, `desktop/src/app/tests/`: `\left` completion/validation, scrollable command popup, trailing empty-space `hit_test_caret`, and regression tests.
