# Spec Delta

## MODIFIED Requirements

### Requirement: Global status bar navigation
The status bar SHALL start with a sidebar label toggle followed by icon-only Batch DOCX, Settings, and About buttons, then the readiness dot and existing messages. Vertical dividers SHALL separate the first button from the view group and the view group from the readiness dot. The four buttons SHALL use transparent idle fills and hover feedback, with the active secondary view styled like the selected MathType or OMML output target.

#### Scenario: Global navigation controls have consistent geometry
- **WHEN** the application renders any view in Light or Dark mode
- **THEN** the four buttons use `28 x 28`-pixel rounded-square backgrounds with `6`-pixel corner radii, `6`-pixel padding, `16 x 16` icons, `4`-pixel gaps, and a shared vertical centerline with the dot and messages inside the `40`-pixel status bar
- **AND** both vertical group dividers are `20` pixels tall and vertically centered
- **AND** the layout gap after the final divider and before the readiness indicator is `8` pixels
- **AND** each icon button exposes an action tooltip and accessible name

#### Scenario: Navigation switches views and highlights the current view
- **WHEN** the user clicks Batch DOCX, Settings, or About from the editor or another secondary view
- **THEN** the corresponding view opens with its button highlighted using the output target selection fill and foreground colors
- **AND** the Back button returns to the editor with the unsaved equation and LaTeX source preserved

#### Scenario: Busy operations and modals block navigation
- **WHEN** a busy operation or modal disables workspace navigation
- **THEN** the four navigation controls become disabled

#### Scenario: Dirty LaTeX drafts retain navigation access
- **WHEN** the editor contains an unparsed LaTeX draft and is otherwise interactive
- **THEN** the four status navigation controls remain enabled
