# Spec Delta

## MODIFIED Requirements

### Requirement: One-sided left delimiter options in Custom matrix dialog
The **Custom matrix** dialog SHALL expose **Rows**, **Columns**, and **Delimiters** without an **Alignment** selector, including one-sided left delimiter options (`Left brace {` and `Left bracket [`) in **Delimiters**. Selecting `Left brace {` or `Left bracket [` SHALL produce a left-aligned `<mtable>` (`columnalign="left"`) that exports as `\begin{aligned} ... \end{aligned}` across any row and column count, while selecting `None`, `Parentheses ( )`, `Brackets [ ]`, `Braces { }`, `Bars | |`, or `Double bars ‖ ‖` SHALL produce an unattributed `<mtable>` that exports as `\begin{matrix} ... \end{matrix}`.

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
