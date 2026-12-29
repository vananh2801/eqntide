## ADDED Requirements

### Requirement: Multiline TikZ source fidelity
Office TikZ compilation and Desktop editing SHALL interpret CRLF, CR, LF and vertical tab as logical line breaks, preserving indentation, blank lines and literal TeX commands.

#### Scenario: Toggle a commented block
- **WHEN** a soft break ends a comment inside a selected picture
- **THEN** analysis returns original text and UTF-16 bounds and compilation receives LF-separated code including commands after the comment

#### Scenario: Reopen a legacy image
- **WHEN** Edit loads code containing Office paragraphs from a tag or PNG
- **THEN** each paragraph appears on its own line and saving preserves those lines

#### Scenario: Insert and toggle
- **WHEN** the user inserts multiline code and toggles the image to text and back
- **THEN** reopening shows the same logical lines

#### Scenario: Word removes multiline source
- **WHEN** a selected multiline block ends immediately before the final paragraph mark
- **THEN** the picture replaces only the selected source and no empty paragraph is added
