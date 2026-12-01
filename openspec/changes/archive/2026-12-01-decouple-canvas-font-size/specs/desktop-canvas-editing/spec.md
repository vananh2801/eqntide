# Spec Delta

## ADDED Requirements

### Requirement: Canvas magnification independent of output font size
The Equation Canvas SHALL display equations at a fixed 12 pt base size multiplied by canvas Zoom, independently of Office session and footer Font size. Footer Zoom and Ctrl+Wheel SHALL retain their existing behavior. Font size SHALL continue to determine output size.

#### Scenario: Office insertion point font size does not scale the canvas
- **WHEN** the same equation is opened from Word, PowerPoint, WPS Docs, or WPS Slides at insertion points with different font sizes and the same canvas Zoom
- **THEN** its canvas dimensions are identical, while the session Font size retains the supplied value for insertion back into the document

#### Scenario: Footer Font size changes output without resizing the preview
- **WHEN** the user changes footer Font size in an Office or standalone session without changing the equation or Zoom
- **THEN** the canvas equation dimensions remain unchanged and subsequent save, insertion, or export uses the selected output font size

#### Scenario: Zoom continues to control canvas magnification
- **WHEN** the user adjusts footer Zoom or performs Ctrl+Wheel over the enabled Equation Canvas
- **THEN** the preview scales using the current Zoom with the existing bounds, increments, persistence, and Ctrl+Wheel pointer anchoring, without changing output Font size

### Requirement: Canvas interaction geometry matches the fixed preview size
The Equation Canvas SHALL keep caret, selection, placeholders, and pointer hit testing aligned with its fixed-base-size preview at every supported Zoom, independently of output Font size.

#### Scenario: Editing remains aligned after output font size changes
- **WHEN** an equation containing fractions, scripts, and empty slots is loaded with a large output font size or its footer Font size is changed
- **THEN** clicks select the visible symbols and slots, and caret and selection geometry remain aligned with the displayed equation before and after zooming
