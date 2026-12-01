# desktop-system-equations Specification

## Purpose

Enables direct entry and expansion of multi-line systems of equations with a single left curly brace (`{`) or single left square bracket (`[`) across the Fences palette, Custom matrix dialog, and Equation Canvas keyboard editing.

## Requirements

### Requirement: One-column left-fenced system templates in Fences palette
The **Fences** palette SHALL provide one-column, left-aligned system-of-equations templates with a single left delimiter and no right delimiter for both curly braces (`{`, 2-row and 3-row) and square brackets (`[`, 2-row and 3-row), alongside existing two-column piecewise `cases` templates.

#### Scenario: Inserting a 2-row or 3-row curly-brace system template
- **WHEN** the user clicks the 2-row or 3-row single-left-brace 1-column system template in the **Fences** palette
- **THEN** the editor inserts a single stretchy `{` on the left enclosing a 2×1 or 3×1 left-aligned table with empty editable row slots and places the caret in the first row

#### Scenario: Inserting a 2-row or 3-row square-bracket system template
- **WHEN** the user clicks the 2-row or 3-row single-left-bracket 1-column system template in the **Fences** palette
- **THEN** the editor inserts a single stretchy `[` on the left enclosing a 2×1 or 3×1 left-aligned table with empty editable row slots and places the caret in the first row

#### Scenario: System templates export cleanly across supported formats
- **WHEN** a user fills equations into any 1-column `{` or `[` system template
- **THEN** the equation renders with a full-height left delimiter and serializes cleanly to LaTeX, OMML, and MathType/MTEF without extra empty columns

### Requirement: One-sided left delimiter options in Custom matrix dialog
**Custom matrix** SHALL expose **Rows**, **Columns**, and **Delimiters** without **Alignment**. One-sided left braces or brackets SHALL create left-aligned tables exported as `aligned`; all other listed delimiter choices SHALL create unattributed tables exported as `matrix`, for any row and column count.

#### Scenario: Delimiter choices determine table alignment and LaTeX environment
- **WHEN** the user configures any row and column count and selects a delimiter in **Custom matrix**
- **THEN** The **Custom matrix** dialog SHALL expose **Rows**, **Columns**, and **Delimiters** without an **Alignment** selector, including one-sided left delimiter options (`Left brace {` and `Left bracket [`) in **Delimiters**. Selecting `Left brace {` or `Left bracket [` SHALL produce a left-aligned `<mtable>` (`columnalign="left"`) that exports as `\begin{aligned} ... \end{aligned}` across any row and column count, while selecting `None`, `Parentheses ( )`, `Brackets [ ]`, `Braces { }`, `Bars | |`, or `Double bars ‖ ‖` SHALL produce an unattributed `<mtable>` that exports as `\begin{matrix} ... \end{matrix}`.

#### Scenario: Creating a 4-row left-aligned curly-brace system via Custom matrix
- **WHEN** the user opens **Custom matrix**, sets **Rows** to `4`, **Columns** to `1`, **Delimiters** to `Left brace {`, and clicks **Save**
- **THEN** the editor inserts a single stretchy `{` on the left wrapping a 4×1 left-aligned table (`columnalign="left"`) that serializes as `\left\{ \begin{aligned} ... \end{aligned}\right.` and places the caret in the first cell

#### Scenario: Creating a multi-row square-bracket system via Custom matrix
- **WHEN** the user opens **Custom matrix**, selects `Left bracket [`, and clicks **Save**
- **THEN** the editor inserts a single stretchy `[` on the left wrapping the configured left-aligned table (`columnalign="left"`) with no right delimiter and serializes as `\left[ \begin{aligned} ... \end{aligned}\right.`

#### Scenario: Creating a multi-column left-delimited system via Custom matrix
- **WHEN** the user opens **Custom matrix**, sets **Columns** to `2` or more, selects `Left brace {` or `Left bracket [`, and clicks **Save**
- **THEN** the editor inserts the corresponding single left delimiter wrapping a left-aligned table whose columns serialize as `&`-separated entries inside `\begin{aligned} ... \end{aligned}`, remaining consistent with `+ col` and `− col`

#### Scenario: Creating a matrix via Custom matrix omits alignment and exports as matrix
- **WHEN** the user opens **Custom matrix**, chooses `None`, `Parentheses ( )`, `Brackets [ ]`, `Braces { }`, `Bars | |`, or `Double bars ‖ ‖`, and clicks **Save**
- **THEN** the dialog displays no **Alignment** control, the inserted `<mtable>` omits `columnalign`, and `LaTeX source` exports `\begin{matrix} ... \end{matrix}` (with matching `\left...\right` delimiters when fenced) rather than `\begin{array}{...}`

### Requirement: Enter inserts or promotes rows for systems and matrices on the Equation Canvas
In Math mode, when no LaTeX command buffer or active IME preedit is open, pressing `Enter` SHALL insert a new row below the caret inside a table or promote a single-slot left-fenced expression (`{` or `[`) into a two-row left-aligned system. Either action is a single undoable edit.

#### Scenario: Enter inside a table row inserts a new row below and moves the caret
- **WHEN** the caret is in Math mode inside a row of a table (`mtable`, including a system of equations or matrix) and the user presses `Enter` without an active command buffer
- **THEN** a new row with the same column count is inserted immediately below the current row, the caret moves to the first cell of the new row, and `Undo` reverts the entire row insertion in one step

#### Scenario: Enter inside a single-slot left brace or bracket promotes it to a 2-row system
- **WHEN** the user inserts a one-sided left brace (`{□`) or left bracket (`[□`), optionally types an equation such as `x + 2 = 1`, and presses `Enter` in Math mode without an active command buffer
- **THEN** the fenced content is placed into row 1 of a 2×1 left-aligned table under that same left delimiter, a new empty row 2 is created below it with the caret inside row 2, and `Undo` restores the single-slot fenced expression in one step

#### Scenario: Enter during an active LaTeX command buffer keeps command commit behavior
- **WHEN** the user is typing a `\` command in the Equation Canvas command buffer and presses `Enter`
- **THEN** `Enter` applies command confirmation rules. Text insertion requires a complete `\text{...}` argument, and no extra table row is inserted

#### Scenario: Enter outside a table or one-sided left fence is a no-op
- **WHEN** the caret is in Math mode at the top-level row or inside a non-table structure other than a one-sided `{` or `[` fence and the user presses `Enter` without an active command buffer
- **THEN** the equation remains unchanged

#### Scenario: Enter inside a text span takes priority over row editing
- **WHEN** the user presses Enter with the caret inside an existing text span, including inside a table cell
- **THEN** the caret moves after that span in Math mode in the same row

### Requirement: Backspace and Delete remove an empty table row
When the caret is inside an empty table cell (`mtr`) or a selection spans table cells, `Backspace` and `Delete` SHALL remove empty rows in multi-row tables as a single undoable edit, use selection-first deletion for partially filled rows or single-row empty tables, and reset partial-row cell selections cleanly without corrupting `<mtr>`/`<mtd>` tags.

#### Scenario: Backspace on an empty row removes it and moves caret to the previous row
- **WHEN** a table has at least two rows, all cells in the caret's current row are empty (including rows that previously held characters since deleted), and the user presses `Backspace`
- **THEN** that row is removed from the table, the caret moves to the end of the previous row (or the start of the new first row if row 0 was removed), and `Undo` restores the removed row in one step

#### Scenario: Delete on an empty row removes it and moves caret to the next row
- **WHEN** a table has at least two rows, all cells in the caret's current row are empty, and the user presses `Delete`
- **THEN** that row is removed from the table, the caret moves to the start of the next row (or the end of the previous row if the last row was removed), and `Undo` restores the removed row in one step

#### Scenario: Non-empty rows and single-row tables are not removed by Backspace or Delete
- **WHEN** another cell in the same row contains content, or the table has only one row, and the user presses `Backspace` or `Delete` once in an empty cell
- **THEN** the row is preserved in the table (selected rather than immediately removed)

#### Scenario: Backspace or Delete in an empty cell of a partially filled multi-cell row selects the row
- **WHEN** a table row has multiple cells where at least one cell is non-empty and the caret is in an empty cell of that row, and the user presses `Backspace` or `Delete`
- **THEN** the entire row is highlighted as selected with the caret at the end of the row, and pressing `Backspace` or `Delete` again removes that row (when the table has two or more rows) or deletes/selects the single-row table

#### Scenario: Single-row empty table uses selection-first deletion
- **WHEN** a table has only one row whose cells are all empty and the user presses `Backspace` or `Delete`
- **THEN** the first press selects the table (or its enclosing fenced wrapper), and a second `Backspace` or `Delete` removes the table or fenced structure

#### Scenario: Drag-selecting an empty or populated table row and pressing Backspace or Delete removes the row cleanly
- **WHEN** the user selects an entire row of a multi-row table (including an empty row) and presses `Backspace` or `Delete`
- **THEN** the `<mtr>` row is removed from `<mtable>` and reflected in both the canvas render and LaTeX output rather than shrinking empty boxes or leaving stale `&`/`\\` separators
