# physics-equation-conversion Specification

## Purpose

Keep physics equations editable across LaTeX, Word OMML, MathType OLE and EMF files containing MathType data, even after the original source becomes unavailable.

## Requirements

### Requirement: Editable conversion across four formats
For each supported physics form, EqnTide SHALL preserve an equivalent editable equation on every directed conversion between LaTeX, OMML, MathType and EMF with readable MTEF. Each supported export SHALL work offline. Every return path SHALL preserve values, signs, significant digits, unit case and spacing, styles, scripts, fraction structure, accents, fences and operators.

#### Scenario: Independent source and destination pairs
- **WHEN** each format is used as input, exported to each of the other three formats and converted back
- **THEN** the reopened equation retains the expected structure and appearance even when checked independently of saved LaTeX
- **AND** editing a coefficient or exponent and converting again updates that component without changing unrelated terms

#### Scenario: A worksheet moves between applications
- **WHEN** a worksheet containing Vietnamese text, `g=\qty[output-decimal-marker={,}]{9.81}{m/s^2}`, an accented vector and a mixed partial derivative goes through DOCX batch conversion from OMML to MathType and back
- **THEN** surrounding text, number and order of equations, decimal spacing, unit powers, vector accents and derivative operands survive
- **AND** Insert Equation, Edit Equation and Toggle LaTeX agree with the corresponding single-equation conversions

### Requirement: Source recovery follows the current equation
EqnTide SHALL prefer representable verified LaTeX in MathType and MTEF-bearing EMF. For OMML and missing, stale or unrepresentable source it SHALL generate equivalent parseable LaTeX from the current body. No conversion SHALL require custom OMML metadata or an intact source comment to reconstruct supported math.

#### Scenario: Verified package source
- **WHEN** an unchanged `\qty{4.7}{\kilo\ohm}` is saved as MathType or EMF and reopened with its verified source
- **THEN** LaTeX export returns the original command and arguments
- **AND** an edit outside this group preserves the unaffected group when it can still be verified

#### Scenario: Source lost or stale
- **WHEN** the body now contains 5.6 instead of 4.7, the source comment is removed, source includes non-storable Vietnamese text, or the equation passes through OMML alone
- **THEN** export describes the current body including its actual value, text and unit, and re-parsing that LaTeX yields equivalent math
- **AND** an outdated source cannot overwrite an external edit

### Requirement: EMF visual and embedded equation integrity
Every supported physics EMF export SHALL contain a vector rendering and readable MTEF for the same equation. Paired MathType OLE and EMF SHALL contain identical MTEF bytes. Failure to encode required equation data SHALL be reported before reporting editable export success.

#### Scenario: Standalone and embedded pictures
- **WHEN** an equation containing a fraction, a long vector, a negative power, a unit gap and isotope prescripts is exported standalone and as a MathType preview
- **THEN** both pictures show complete glyphs with correct baseline placement and no clipping or missing accents at the chosen font size
- **AND** decoding each picture alone recovers the editable equation and the paired preview payload equals the OLE payload

#### Scenario: Unreadable picture
- **WHEN** an external EMF lacks readable MTEF or contains a malformed payload
- **THEN** conversion of that picture alone reports the missing or invalid equation data and leaves the original intact

### Requirement: Observable package compatibility
Each documented form SHALL have a reproducible comparison against its actual LaTeX provider with explicit options and a verification of all supported output formats. Package comparisons SHALL account for different fonts while preserving mathematical and typographical distinctions.

#### Scenario: A supported form is checked for publication
- **WHEN** a command is added to the supported equation inventory
- **THEN** its reference records the package version, input and expected notation, and checks cover the four formats including comment-free decoding and visual output
- **AND** missing reference tools are reported separately from successful comparisons

### Requirement: Compatibility of general vector export
General EMF export SHALL retain the vector-only fallback for drawable equations exceeding MTEF capabilities. Supported physics equations SHALL still embed readable data. Exports promising editable MathType objects SHALL fail if encoding fails.

#### Scenario: Oversized matrix
- **WHEN** a drawable matrix exceeds the MTEF dimension limit
- **THEN** standalone vector export succeeds without an invalid payload and editable MathType conversion reports an error
