# Spec Delta

## ADDED Requirements

### Requirement: Deterministic package command meanings in equations
Equation input SHALL use the same package conventions across authoring and conversion regardless of the local TeX installation or active TikZ template. Existing core commands SHALL keep their meaning. Supported aliases SHALL map to equivalent mathematical structures.

#### Scenario: Conflicting names
- **WHEN** the input is `a\div b`, `\divergence\vb{E}`, `\qty{5}{\metre}` or `\quantity(x+y)`
- **THEN** the results are division, divergence, a physical quantity and a parenthesized sum respectively
- **AND** `\qty(x+y)` produces a diagnostic directing the author to `\quantity(x+y)`

#### Scenario: Distinct Dirac argument conventions
- **WHEN** a formula contains `\braket{a}{b}`, `\braket{a|b}` or `\Braket{a|A|b}`
- **THEN** the two-group physics form and the single-group braket forms consume exactly their arguments and preserve every separator and subsequent term

### Requirement: Portable LaTeX from physics structures
Without verified source, serialization SHALL emit explicit, reparseable expressions using standard LaTeX and AMS forms where available. It SHALL preserve necessary existing extensions and SHALL avoid guessing original package macros from ordinary math.

#### Scenario: Canonical units and derivatives
- **WHEN** OMML contains the equivalents of `\qty{9.81}{m/s^2}` and `\dv{x}{t}`
- **THEN** generated LaTeX is equivalent to `9.81\,\mathrm{m/s^{2}}` and `\frac{\mathrm{d}x}{\mathrm{d}t}` respectively
- **AND** subsequent parsing and serialization preserve the same structures and spacing without additional wrappers

#### Scenario: Existing equations remain stable
- **WHEN** input includes `\vec{x}`, `\mathrm{kg/m}`, `3{,}14`, `\text{ với }`, `\sin x` or an ordinary product `mV`
- **THEN** existing normalization and text boundaries remain intact without inferring a physical quantity

### Requirement: Canonical aliases in verified equation source
The editor, bridge and conversion service SHALL use primary command forms for existing and new equation aliases on commit and LaTeX export. MTEF writers SHALL store normalized source when representable. Readers SHALL normalize verified legacy source. Distinct commands, explicit groups and literal text SHALL survive normalization.

#### Scenario: Mixed equation with nested aliases
- **WHEN** the user commits `\dv{\vb{v}}{t}\le\SI{5}{\metre}`
- **THEN** the exported LaTeX and stored MTEF source are `\dv{\mathbf{v}}{t}\leq\qty{5}{\metre}`
- **AND** exporting the result again produces the same source

#### Scenario: Reopening a legacy equation
- **WHEN** a MathType or editable EMF equation contains a legacy MTEF source record with `\vb{F}`
- **THEN** the reader returns `\mathbf{F}` if the original and normalized source both match the body
- **AND** a stale record is discarded and the equation body determines the output

### Requirement: Unsupported package syntax is explicit
Malformed or unsupported forms of recognized physics commands SHALL report an actionable error. Conversion SHALL preserve the affected original when the requested output cannot faithfully represent it.

#### Scenario: Unsupported or incomplete input
- **WHEN** conversion encounters `\qty{5}`, `\unit{\unknownunit}`, `\qty[unknown-key=true]{5}{m}`, malformed reaction syntax or an excessive nesting depth
- **THEN** the diagnostic identifies the offending command, option or limit, with no silently dropped content or misleading successful conversion
- **AND** batch processing retains the affected original and follows the existing failure reporting policy

### Requirement: Shared package command metadata
The core catalog SHALL supply the parser and both completion surfaces with package identities, supported signatures and unit vocabulary. Package-specific overloads SHALL remain distinguishable.

#### Scenario: One catalog and one equation pipeline
- **WHEN** a user enters an expression combining `\frac`, `\SI` and `\dv`
- **THEN** completions come from the existing command inventory and native parsing produces ordinary editable nodes in a single tree
- **AND** source handling, serialization and format conversion use the existing equation pipeline without selecting a subject or a separate catalog

#### Scenario: Package provenance
- **WHEN** clients query qty, dv or braket
- **THEN** the catalog identifies siunitx, physics and the applicable braket signatures without requiring desktop-specific command definitions
