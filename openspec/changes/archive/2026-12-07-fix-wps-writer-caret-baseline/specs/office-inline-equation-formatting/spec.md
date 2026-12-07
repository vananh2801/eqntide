## MODIFIED Requirements

### Requirement: Continuation formatting survives caret re-entry
Inline MathType insertion SHALL persist the source prose font properties on the document's equation carrier run, independently of its image dimensions and baseline. Returning to the equation boundary after navigation or reopening SHALL inherit the persisted prose properties.

#### Scenario: Navigate left and right after inserting without typing
- **WHEN** a user inserts an inline equation after 72pt prose, types nothing, moves left of the equation, and moves right again
- **THEN** text typed after the equation retains 72pt and the source bold and italic values

#### Scenario: Return from a 13pt paragraph below
- **WHEN** a user moves from a following 13pt paragraph back to the end of the 72pt equation paragraph
- **THEN** subsequent text uses the persisted 72pt context
- **AND** the following paragraph remains 13pt

#### Scenario: Save and reopen before continuing
- **WHEN** a user saves and reopens a document after inserting a 72pt inline equation
- **THEN** the document retains explicit 72pt prose properties on the equation carrier run without changing its image size or baseline

#### Scenario: Type the first letter after crossing an inserted equation in WPS Writer
- **WHEN** a WPS Writer user inserts an inline MathType equation with nonzero depth in normal prose, presses Left then Right across it, and types a letter
- **THEN** the first letter SHALL have a font position of zero points and retain the source prose font family, size, bold and italic
- **AND** the equation keeps its alignment and adjacent text and paragraph marks retain their formatting

On WPS Writer 12.1.2.29182, immediate typing passed even on the affected release. The regression check must inspect the first typed character after keyboard navigation. In the native fraction fixture, the picture retained −14pt while the first letter had 0pt. WPS can reconstruct the hidden field terminator when opening a document saved before any letter was typed. Record that bare-equation reopen case separately from a save after typing (see `docs/OFFICE_ADDIN_NATIVE_TESTS.md`).

#### Scenario: WPS exposes an EMBED field before it exposes the inline shape
- **WHEN** WPS imports the inline MathType equation as a verifiable EMBED field but its shape collection is still empty
- **THEN** typing immediately or after one Left and one Right produces ordinary prose at 0pt
- **AND** the equation retains its own vertical position and arrow traversal needs no extra keystroke

#### Scenario: WPS inserts immediately before intentionally shifted prose
- **WHEN** the user inserts in normal prose immediately before a raised or lowered suffix, crosses the new equation with Left then Right, and types a letter
- **THEN** only the newly typed letter takes the normal prose baseline
- **AND** the suffix and paragraph mark retain their original formatting after typing and after saving and reopening

#### Scenario: WPS exposes an ambiguous or adjacent field
- **WHEN** the import cannot identify exactly one complete MathType field inside its own inserted range
- **THEN** the add-in uses the verified insertion endpoint for caret placement and preserves the formatting of adjacent fields, objects and prose
