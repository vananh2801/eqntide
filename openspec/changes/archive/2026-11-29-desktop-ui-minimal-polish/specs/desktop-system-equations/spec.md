## MODIFIED Requirements

### Requirement: One-sided left delimiter options in Custom matrix dialog
The **Custom matrix** dialog SHALL include one-sided left delimiter options (`Left brace {` and `Left bracket [`) in its **Delimiters** selector so users can create left-fenced systems or matrices of arbitrary row and column counts (including `N × 1` left-aligned systems).

#### Scenario: Creating a 4-row left-aligned curly-brace system via Custom matrix
- **WHEN** the user opens **Custom matrix**, sets **Rows** to `4`, **Columns** to `1`, **Alignment** to `Left`, **Delimiters** to `Left brace {`, and clicks **Save**
- **THEN** the editor inserts a single stretchy `{` on the left wrapping a 4×1 left-aligned table and places the caret in the first cell

#### Scenario: Creating a multi-row square-bracket system via Custom matrix
- **WHEN** the user opens **Custom matrix**, selects `Left bracket [`, and clicks **Save**
- **THEN** the editor inserts a single stretchy `[` on the left wrapping the configured table with no right delimiter
