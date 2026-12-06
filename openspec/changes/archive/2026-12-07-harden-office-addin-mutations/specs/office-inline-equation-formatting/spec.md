# Spec Delta

## ADDED Requirements

### Requirement: Baseline correction is limited to owned equation operations
Word and WPS Writer SHALL limit baseline correction to the verified equation carrier and continuation caret of a successful EqnTide operation. Navigation and document events SHALL preserve intentional raised or lowered text, subscript, superscript and pre-existing paragraph formatting outside that operation. Nonzero position alone SHALL NOT authorize correction.

#### Scenario: Navigate past intentionally raised or lowered prose
- **WHEN** the user clicks or moves the caret after ordinary text with an intentional positive or negative font position
- **THEN** the text and its paragraph retain their original position and supported font properties
- **AND** the add-in does not change content solely because a selection or document event occurred

#### Scenario: Type or navigate in ordinary superscript and subscript
- **WHEN** the user works in ordinary superscript or subscript text without a pending EqnTide operation
- **THEN** the existing characters and typing format remain unchanged by the add-in

#### Scenario: Insert next to existing raised text
- **WHEN** a successful equation insertion is followed by pre-existing raised or lowered text in the same paragraph
- **THEN** the continuation caret uses the captured prose family, size, bold and italic with a normal baseline
- **AND** the pre-existing following text and paragraph mark retain their original formatting

#### Scenario: Finish a failed or cancelled operation
- **WHEN** an EqnTide operation fails, is cancelled or is superseded
- **THEN** its baseline-correction authority ends and cannot affect later typing or another document

#### Scenario: Host does not expose imported equation handles
- **WHEN** the equation package is successfully inserted but the host has not exposed its shape or native equation handle
- **THEN** the available package baseline and persisted continuation properties are retained
- **AND** the add-in does not scan or normalize unrelated text to compensate for the missing handle
