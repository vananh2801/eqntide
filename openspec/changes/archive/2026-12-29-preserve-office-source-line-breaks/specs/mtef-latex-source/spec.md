## ADDED Requirements

### Requirement: Logical lines in editable equation bodies
Desktop SHALL show internal CRLF, CR, LF and vertical tab breaks in verified LaTeX bodies as single newlines.

#### Scenario: Edit a toggled equation
- **WHEN** the embedded source contains multiple paragraphs and a LaTeX row separator
- **THEN** the editor preserves the paragraphs and the literal row separator

#### Scenario: Display delimiters on separate lines
- **WHEN** Toggle LaTeX converts a display expression with separate delimiter lines to a verified MathType picture and back
- **THEN** the line breaks immediately inside the delimiters survive
