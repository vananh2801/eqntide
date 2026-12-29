## ADDED Requirements

### Requirement: Multiline LaTeX picture toggle
Slide add-ins SHALL use double dollar delimiters when returning multiline equation text and single dollar delimiters for single-line text.

#### Scenario: Repeated toggle
- **WHEN** a multiline matrix toggles from a picture to source and back
- **THEN** the display scanner recognizes the entire returned block and converts it into one picture
