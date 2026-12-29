# mtef-latex-source Specification

## Purpose

Keep editable LaTeX and explicit formatting groups aligned with the current equation across MTEF saves and subsequent edits.

## Requirements

### Requirement: Current source on every MTEF save
EqnTide SHALL embed a TeX Input Language comment for each MTEF equation with verifiable, losslessly representable LaTeX. It SHALL prefer valid committed source and otherwise generate equivalent source from the current equation. OLE and every accompanying MTEF-bearing preview SHALL contain identical MTEF.

#### Scenario: Insert Equation from canvas
- **WHEN** a user inserts a fraction using the palette and types the operands directly
- **THEN** the saved equation includes generated LaTeX for the completed fraction even without Toggle LaTeX

#### Scenario: Edit Equation from canvas
- **WHEN** a user changes 1 to 3 in an existing equation and saves via Edit Equation
- **THEN** reopening shows the updated expression in both the canvas and embedded LaTeX, including when the original had no comment

#### Scenario: Batch conversion
- **WHEN** desktop or CLI batch conversion produces MTEF from representable OMML
- **THEN** each converted object and its MTEF-bearing preview contain the same generated source and body

#### Scenario: No reliable serialization
- **WHEN** a draft is invalid and no equivalent source can be safely serialized for the committed equation
- **THEN** the saved body retains the committed equation without a misleading source comment

### Requirement: Explicit formatting boundaries
EqnTide SHALL restore verified source groups on reopen and preserve unaffected explicit groups during partial edits. Equivalent spacing and script brace normalization are permitted.

#### Scenario: Typed or toggled LaTeX
- **WHEN** Insert Equation or Toggle LaTeX saves \mathit{ABC}, \mathrm{kg/m}, \mathbf{(c.g.c)} or \mathbf{x^2-2x+1=0} and Edit Equation reopens it
- **THEN** each original command still encloses its complete argument

#### Scenario: Distinct scopes remain distinct
- **WHEN** the user edits a trailing number outside \mathbf{a}\mathbf{b}, \mathbf{a+b} or \mathbf{a}+\mathbf{b} and saves
- **THEN** each expression retains its original grouping and operator scope after reopening

### Requirement: Safe source recovery
Readers SHALL accept only bounded, parseable source consistent with the current body. Missing, stale, malformed or unsupported comments SHALL leave any independently readable body usable.

#### Scenario: External edit
- **WHEN** a MathType edit removes the comment or updates the equation body to 3 while an older source comment still says 1
- **THEN** the stale source comment is rejected and the decoded equation body containing 3 is used

#### Scenario: Paired OLE and preview disagreement
- **WHEN** an equation's preview metafile and paired OLE contain different valid MTEF payloads (for example, a broken OLE link) or an unreadable preview paired with a valid OLE
- **THEN** a readable preview (after existing legacy headerless preview repair) takes precedence over a mismatched OLE, and a valid OLE is used when the preview is missing or unreadable
- **AND** any source comment is accepted only when it verifies against the chosen body

#### Scenario: Legacy or malformed input
- **WHEN** an equation has no comment or a safely skippable invalid comment
- **THEN** the body opens using ordinary MTEF decoding without executing embedded commands

### Requirement: Logical lines in editable equation bodies
Desktop SHALL show internal CRLF, CR, LF and vertical tab breaks in verified LaTeX bodies as single newlines.

#### Scenario: Edit a toggled equation
- **WHEN** the embedded source contains multiple paragraphs and a LaTeX row separator
- **THEN** the editor preserves the paragraphs and the literal row separator

#### Scenario: Display delimiters on separate lines
- **WHEN** Toggle LaTeX converts a display expression with separate delimiter lines to a verified MathType picture and back
- **THEN** the line breaks immediately inside the delimiters survive
