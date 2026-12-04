# omml-structural-validity Specification

## Purpose

Ensures generated OMML limit objects contain their required arguments and matrices remain within supported schema dimensions, preventing successful conversions from returning these invalid structures.

## Requirements

### Requirement: Required arguments for empty limit objects
When converting childless MathML `mover` or `munder` nodes to OMML, the encoder SHALL emit the corresponding limit object with both a base argument and a limit argument, in schema order, even when both arguments are empty.

#### Scenario: Childless upper limit contains both required arguments
- **WHEN** `<math><mover/></math>` is converted to OMML
- **THEN** its `m:limUpp` object contains `m:e` followed by `m:lim`, both empty, rather than a childless `m:limUpp`

#### Scenario: Childless lower limit contains both required arguments
- **WHEN** `<math><munder/></math>` is converted to OMML
- **THEN** its `m:limLow` object contains `m:e` followed by `m:lim`, both empty, rather than a childless `m:limLow`

#### Scenario: Empty limit nested in another structure remains valid
- **WHEN** a childless `mover` or `munder` is nested in a fraction or matrix cell and converted to OMML
- **THEN** the nested limit object retains both required arguments without altering its surrounding structure

### Requirement: Supported matrix dimensions
OMML matrix encoding SHALL accept at most 256 rows and 64 columns, measuring columns by the widest row after filtering matrix rows and cells. It SHALL reject oversized matrices with a descriptive conversion error and SHALL NOT silently truncate or return partially encoded OMML.

#### Scenario: Maximum supported dimensions remain encodable
- **WHEN** matrices with 256 rows and one column, or one row and 64 columns, are converted to OMML
- **THEN** conversion succeeds and retains every input cell

#### Scenario: Too many columns are rejected
- **WHEN** a matrix contains a row with 65 cells, including when other rows are shorter
- **THEN** conversion fails with an error identifying the column limit instead of returning an invalid `m:mr`

#### Scenario: Too many rows are rejected
- **WHEN** a matrix contains 257 rows
- **THEN** conversion fails with an error identifying the row limit instead of returning an invalid `m:m`

#### Scenario: Nested oversized matrix is rejected
- **WHEN** an oversized matrix is nested in an otherwise supported expression
- **THEN** conversion of that expression fails rather than returning invalid nested OMML

### Requirement: Valid minimum matrix dimensions
OMML matrix encoding SHALL preserve the normalization of empty and ragged MathML matrices to at least one row and one cell per row, padding shorter rows to the widest supported row without dropping content.

#### Scenario: Empty matrix retains a required row and cell
- **WHEN** an empty `mtable`, or an `mtable` containing empty `mtr` nodes, is converted to OMML
- **THEN** the result contains at least one `m:mr` and every row contains at least one `m:e`

#### Scenario: Ragged supported matrix retains and pads cells
- **WHEN** a matrix has supported dimensions and rows of different lengths
- **THEN** all row contents are preserved and shorter rows are padded with empty `m:e` arguments to the widest row
