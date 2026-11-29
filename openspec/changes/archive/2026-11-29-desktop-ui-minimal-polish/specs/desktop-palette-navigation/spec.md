## MODIFIED Requirements

### Requirement: Horizontal palette navigation without a scrollbar
The palette SHALL use the full available width for the tile viewport and omit scrollbars and navigation buttons. When its tiles overflow horizontally, it SHALL support primary-button drag and vertical mouse-wheel scrolling sharing a horizontal offset clamped to the scrollable range, and SHALL paint a two-part overflow indicator strictly inside any clipped edge of the tile viewport (`offset > 0` on the left, `offset < max_offset` on the right): a narrow solid `panel_bg` backing strip (`12px`) at the viewport edge holding a crisp directional chevron that blocks pointer hover, tooltips, and tile clicks underneath (while preserving drag and wheel scrolling), adjacent to a `14px` horizontal gradient fading from `panel_bg` into `Color32::TRANSPARENT` inward.

#### Scenario: Overflowing tiles use the full palette width
- **WHEN** the active category contains more tiles than can fit across three rows
- **THEN** the tile viewport spans the available palette width without side controls or a scrollbar
- **AND** when `offset == 0` only the right clipped edge shows a subtle fade gradient, when `0 < offset < max_offset` both left and right edges show the fade gradient, and when scrolled to the end (`offset == max_offset`) only the left edge shows the fade gradient while exposing the last column

#### Scenario: Dragging from a tile scrolls without activating the tile
- **WHEN** the user holds the primary mouse button in the overflowing tile viewport, including on a tile, and moves horizontally past the drag threshold
- **THEN** the tiles follow the horizontal drag within the scroll bounds
- **AND** releasing the button ends the drag without inserting a symbol or opening the `Custom matrix` dialog

#### Scenario: Clicking a tile preserves its existing action
- **WHEN** the user clicks and releases on a tile without starting a drag
- **THEN** the tile performs its normal action

#### Scenario: A category that fits uses the full palette width
- **WHEN** all tiles in the active category fit within the available palette width, including after a resize or category switch
- **THEN** the tile viewport uses the full width, the horizontal offset is zero, no left or right overflow edge fade is painted, and dragging or using the mouse wheel over the palette leaves its position unchanged
