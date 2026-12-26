# Proposal

## Why

LaTeX command completion on the desktop Equation canvas currently stops suggesting after the first command token, omits many structural and environment templates already supported by the palette and parser, and completes argument-taking commands without inserting braces or positioning the cursor inside the first slot. Meanwhile, the LaTeX source box offers no LaTeX command autocomplete and no keyboard placeholder jumping between `[]` and `{}` slots, creating an inconsistent and slow authoring workflow across the two editor surfaces.

## What Changes

- **Unified two-state LaTeX suggestion workflow across Equation canvas and LaTeX source box**:
  - Extract the active `\token` immediately preceding the cursor so suggestions work on nested commands inside longer expressions (e.g., `\lim_{x \to 0}`, `\frac{\alpha}{\beta}`) as well as at the start of an expression.
  - Open the suggestion list automatically only when actively typing or editing a `\token` (preserving exact `\pin` immediate pin-picker behavior), or manually via `Ctrl+Space` when the cursor is on a `\token`. Moving the caret (`Left`/`Right`/`Up`/`Down`/`Home`/`End`) or clicking never reopens a dismissed list.
  - While the suggestion list is open, `Up`/`Down` navigate with existing paced hold timing, and `Enter` or clicking a suggestion accepts the highlighted suggestion into the active text by replacing only the active `\token`, removing `#?` markers, and placing the caret at the first `#?` slot (e.g., `\frac{|}{}`, `\mathbb{|}`), then hides the suggestion list; `Esc` hides the suggestion list while keeping the typed text intact. On the LaTeX source box, `Tab` also accepts an open suggestion; on the Equation canvas command popup, `Tab` / `Shift+Tab` never accept suggestions and instead jump forward/backward across empty unescaped `[]` and `{}` placeholder slots in the command buffer (matching the LaTeX source box placeholder workflow).
  - **BREAKING (Canvas Enter/Esc behavior while suggestion list is open)**: On the Equation canvas command popup, `Enter` and `Esc` operate on the open suggestion list first (accepting or dismissing the list) and only commit the full buffered expression (`Enter`) or cancel the entire popup (`Esc`) once the suggestion list is closed. Only valid LaTeX (plus empty structural templates such as `\frac{}{}`, `\sqrt{}`, `\left( \right)`, matrices, and cases, which insert visual `#?` placeholder slots) may commit to the canvas; non-structural argument-requiring commands (`\mathbb{}`, `\text{}`, etc.) continue to require valid non-empty arguments.
- **LaTeX source box autocomplete and placeholder navigation**:
  - Add caret-anchored LaTeX command completion to the multiline LaTeX source box using the shared catalog, snippet insertion, undo-stack integration (`Ctrl+Z`/`Ctrl+Y`), and `MenuNavigation` pacing, without interfering with normal multiline editing when the popup is closed.
  - Add `Tab` / `Shift+Tab` navigation in the LaTeX source box (when the suggestion popup is closed) to jump forward and backward across empty unescaped `[]` and `{}` placeholder slots with wraparound, keeping focus inside the source box without inserting literal tab characters.
- **Expanded canonical LaTeX command catalog (`COMMANDS`)**:
  - Add missing templates already supported by the parser and palette: nth roots (`\sqrt[]{}`), big operators/integrals/limits with stacked and `\nolimits` bounds, full `\begin{...}` environment templates (`matrix`, `pmatrix`, `bmatrix`, `vmatrix`, `Vmatrix`, `Bmatrix`, `cases`, `aligned`, `array`, `gathered`) plus missing matrix shorthands (`\matrix`, `\vmatrix`, `\Vmatrix`, `\Bmatrix`, `\aligned`), common number-set shortcuts (`\mathbb{R}`, `\mathbb{Z}`, `\mathbb{N}`, `\mathbb{Q}`, `\mathbb{C}`), labeled braces/brackets/arrows/over-under combinations, `\mathord`, and common `\enclose{...}` presets.
  - Expose context-dependent LaTeX commands (`\limits`, `\nolimits`, `\right`, `\middle`) for non-standalone contexts (LaTeX source box and nested tokens inside buffered canvas expressions) while keeping them excluded from standalone leading canvas insertions.

## Capabilities

### New Capabilities
<!-- None; all behavioral changes extend the existing desktop LaTeX typing capability. -->

### Modified Capabilities
- `desktop-latex-typing`: Update Equation canvas command completion to use active-`\token` matching, two-state list open/closed `Enter`/`Esc` semantics, `Tab`/`Shift+Tab` empty `[]`/`{}` placeholder navigation (without accepting suggestions), `Ctrl+Space` manual re-triggering, snippet brace/caret insertion, empty structural template commits, and the expanded command catalog; add caret-anchored LaTeX autocomplete (`Enter`/`Tab`/click acceptance) and `Tab`/`Shift+Tab` empty `[]`/`{}` placeholder navigation (when closed) to the LaTeX source box.

## Impact

- **`crates/eqntide/src/catalog/`**: Expand `COMMANDS` in `lookup.rs` and add contextual command entries / snippet metadata tests while preserving existing `SYMBOLS`, `ENTRIES`, `PALETTE`, and parser/template invariants.
- **`apps/desktop/src/commands.rs`**: Add shared active-`\token` extraction, snippet expansion (removing `#?` and computing first-slot caret offset), contextual filtering, and empty-structural-template parsing helpers.
- **`apps/desktop/src/app/keyboard/` & `apps/desktop/src/app/canvas/`**: Update Canvas command popup (`completion.rs`), `MenuNavigation` ownership (`menu_navigation.rs`), and `draw_latex_panel` (`painting.rs`) to support source-box completion, caret-anchored popup placement, `Ctrl+Space` re-triggering, and `Tab`/`Shift+Tab` placeholder navigation with `TextEdit` undo integration.
- **`apps/desktop/src/i18n/` & tests**: Update command popup hints if needed and update/extend desktop command completion and source-box unit/UI tests.
