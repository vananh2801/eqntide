# Spec Delta

## ADDED Requirements

### Requirement: Word preserves TikZ placement across edits and conversions
Word SHALL recognize explicitly selected floating EqnTide TikZ pictures after dragging or changing text wrapping. Editing and toggling SHALL preserve the anchor, relative position, alignment and wrapping of the floating object without replacing text at its anchor. Inline diagrams SHALL retain paragraph alignment.

#### Scenario: Edit after moving a wrapped picture
- **WHEN** a user moves a wrapped TikZ picture and opens it with Edit TikZ Image, Edit Equation or double-click
- **THEN** the editor loads that picture's source and saving updates the picture at its current placement with the compiled dimensions

#### Scenario: Toggle a floating picture twice
- **WHEN** a user toggles a floating TikZ picture to source
- **THEN** Word shows editable source in a floating text box
- **AND** toggling that box back uses its current code and placement and produces an editable TikZ picture

#### Scenario: Protect the original and unrelated content
- **WHEN** a floating selection contains an ordinary picture or a TikZ conversion fails
- **THEN** ordinary pictures, failed items and surrounding document text remain intact

#### Scenario: Inline paragraph alignment
- **WHEN** an inline picture is inserted, edited and toggled in a left, center or right aligned paragraph
- **THEN** Word keeps the paragraph alignment and returns the diagram inline
