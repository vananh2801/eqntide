## MODIFIED Requirements

### Requirement: Fixed desktop scrollbars for overflowing content
Desktop scroll areas except the editor palette SHALL use the unified **Equation Canvas** scrollbar style (`6px` fixed thickness, `10px` inner content gap, `extreme_bg` track, muted `scroll_inactive` idle handle, `scroll_hover` color (softened darker from `accent` in Dark mode, lighter in Light mode) on pointer hover, and keeps that `scroll_hover` tone (`scroll_active` = `scroll_hover`) while dragging) for each overflowing axis, occupying dedicated space outside the viewport without changing inner widget text/icon colors. Each scroll area across views SHALL isolate its persisted scroll state (`id_salt`) so navigating between overflowing tabs and fitting tabs (such as **Settings** -> **Back** -> **About**) never flashes or animates a stale scrollbar when the active tab fits. When an axis fits, its scrollbar SHALL be hidden and its space returned to the viewport. The editor palette SHALL omit scrollbars and reserve a constant height for three rows.

#### Scenario: Overflowing content shows a scrollbar while the pointer is elsewhere
- **WHEN** scrollable content outside the editor's palette (**Settings**, **About**, **Batch DOCX**, **Palette Shortcuts**, **LaTeX source**, **Equation Canvas**, or inline `\command` suggestions) overflows and the pointer is outside the scroll area
- **THEN** the scrollbar is visible at `6px` thickness with a `10px` inner gap on an `extreme_bg` track, and its `scroll_inactive` handle is distinguishable from the track in Light and Dark modes without recoloring inner buttons or labels

#### Scenario: Hover and drag preserve scrollbar and viewport dimensions
- **WHEN** the user hovers or drags a scrollbar while the content and available space remain the same
- **THEN** the scrollbar retains its `6px` thickness and position outside the content viewport, the viewport retains its dimensions, and the handle transitions to `scroll_hover` (darker than `accent` in Dark mode, lighter than `accent` in Light mode) on hover and keeps `scroll_active` equal to `scroll_hover` while dragging without recoloring inner widgets

#### Scenario: Content that fits uses the full viewport
- **WHEN** content fits initially or fits after editing, filtering, collapsing rows, or enlarging the window
- **THEN** the corresponding scrollbar is absent from frame 1 and the content viewport uses the available space on that edge

#### Scenario: Switching from an overflowing tab to a fitting tab hides the scrollbar immediately
- **WHEN** the user opens an overflowing tab (**Settings**), clicks **Back**, and opens a shorter fitting tab (**About**)
- **THEN** **About** uses its own isolated scroll state (`id_salt`) and renders with no scrollbar from frame 1, without flashing or animating away a stale scrollbar from **Settings**

#### Scenario: Equation Canvas shows scrollbars on the axes with overflow
- **WHEN** the equation exceeds the available viewport on one or both supported axes
- **THEN** each axis that needs scrolling has its own visible `6px` scrollbar beside or below the viewport, outside the equation content

#### Scenario: Horizontal palette scrollbar leaves all tile rows accessible
- **WHEN** the active palette category exceeds the available width in its three-row layout
- **THEN** the palette displays no scrollbar, all three rows remain fully visible vertically, and the palette occupies the same height as a category that fits
