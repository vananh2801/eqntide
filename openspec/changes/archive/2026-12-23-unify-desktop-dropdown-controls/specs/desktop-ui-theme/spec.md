# Spec Delta

## ADDED Requirements

### Requirement: Consistent desktop dropdown indicators and spacing
The desktop app SHALL use the supplied Tabler carets and shared spacing for Batch DOCX Target and Size, the Keyboard Shortcuts category filter, the Matrix fence selector and the standalone Save format menu. Each control SHALL retain its width and theme colors.

#### Scenario: Closed and disabled dropdowns
- **WHEN** any of the five controls renders with its list closed, including while disabled
- **THEN** it shows exactly one 16px `caret-down.svg` centered in a trailing 30px square within a 30px high control with the same leading label padding as Save
- **AND** a disabled control cannot open its list

#### Scenario: Opening a dropdown
- **WHEN** a user opens any of the five lists
- **THEN** the 16px caret points toward the visible list using `caret-up.svg` above the button and `caret-down.svg` below it, without moving the text or resizing the button
- **AND** the popup has an 8px corner radius, 6px option corners and the same row spacing as Save, with a 6px gap from the trigger
- **AND** Batch and Save open upward while the shortcut and matrix lists can adapt to available space

#### Scenario: A dropdown changes direction to fit the window
- **WHEN** a selector lacks room below and its list opens above the button
- **THEN** the caret points up while the list is above and returns to pointing down when closed

#### Scenario: Closing a dropdown
- **WHEN** selection, Escape, an outside click or another dismissal closes the list
- **THEN** the control returns to the down caret and only a committed selection changes its value

#### Scenario: Single-action selectors
- **WHEN** a user clicks the label or caret of an enabled Batch, shortcut category or matrix selector
- **THEN** the same list opens from either location and the control has a single uninterrupted surface without a divider

## MODIFIED Requirements

### Requirement: Standalone Save split button and upward format popup styling
The standalone footer split Save button and its upward format popup SHALL follow the desktop theme's corner-radius tiers, accent feedback, and popup list styling used by Pinned Formulas and Equation canvas LaTeX command completion.

#### Scenario: Split Save button renders unified primary segments with independent hover
- **WHEN** the standalone split Save button renders in Light or Dark mode (including custom background accent themes)
- **THEN** both segments share the `30px` standard button height with `6px` rounded outer corners, square inner meeting edges separated by a `1px` vertical divider, the bundled `caret-down.svg` when closed or `caret-up.svg` when open on the right segment, and independent primary-accent hover/active fill feedback (with both segments adopting disabled styling together when saving is unavailable)

#### Scenario: Format popup matches Pinned Formulas and command completion styling
- **WHEN** the standalone save format popup opens above the split button
- **THEN** it renders in a standard `8px`-rounded themed popup frame positioned `6px` above and right-aligned with the split button
- **AND** each format option row uses `6px` rounded selectable corners, uniform popup row spacing, tinted-accent selection fill (`selected_bg` / `selected_hover_bg` / `selected_fg`) for the active format, and borderless neutral hover feedback (`control_hover_bg`) with a pointing-hand cursor for inactive formats
