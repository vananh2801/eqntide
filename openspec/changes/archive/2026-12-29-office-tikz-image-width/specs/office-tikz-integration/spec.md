## ADDED Requirements

### Requirement: Initial and returned Office diagram dimensions
Office integrations SHALL supply the initial width in points on TikZ session open. The bridge SHALL expose it in the session snapshot. On save the desktop SHALL return the selected width and height proportional to the rendered image.

#### Scenario: Edit a picture
- **WHEN** editing a floating or inline diagram, including a previously distorted picture
- **THEN** the initial width equals the selected picture's current displayed width and its old height does not determine the new aspect ratio

#### Scenario: Insert in a document or table
- **WHEN** Word or WPS Writer starts Insert TikZ Image in a paragraph or table cell
- **THEN** the initial width is one third of the current section page width less left and right margins, independent of cell width

#### Scenario: Insert in a presentation
- **WHEN** PowerPoint or WPS Slides starts Insert TikZ Image
- **THEN** the initial width is one third of the slide width

#### Scenario: Legacy client
- **WHEN** a host omits the initial width
- **THEN** the session still opens and the native rendered width applies until the user chooses a width
