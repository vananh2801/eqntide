# Spec Delta

## ADDED Requirements

### Requirement: WPS Writer preserves the placement of TikZ diagrams
WPS Writer SHALL preserve paragraph alignment for inline diagrams and retain floating placement, reference frames and wrapping for explicitly selected floating TikZ diagrams across Edit and Toggle. Only the captured target may be replaced. Failed or stale operations SHALL preserve the source and unrelated content.

#### Scenario: Reopen a moved image
- **WHEN** the user drags a wrapped picture and invokes Edit TikZ Image, Edit Equation or double-click
- **THEN** the editor loads the selected diagram and saving replaces it at that placement with the compiled dimensions

#### Scenario: Edit and move floating source
- **WHEN** the user toggles a wrapped image to source, edits or moves the resulting text box, and toggles it again
- **THEN** the new picture reflects the current code and layout without replacing neighboring text

#### Scenario: Keep unrelated or failed selections intact
- **WHEN** the selection also contains ordinary images or compilation fails or the captured source changes during editing
- **THEN** ordinary images, changed targets and failed items remain intact

#### Scenario: Insert and convert inline pictures
- **WHEN** a user inserts and toggles an inline diagram in a left, center or right aligned paragraph
- **THEN** the returned diagram stays inline and the paragraph retains its alignment

#### Scenario: Toggle from a caret inside multiline source
- **WHEN** the caret is inside a TikZ block spanning multiple paragraphs in WPS Writer
- **THEN** only the enclosing block is converted and other blocks in the same story are unchanged
