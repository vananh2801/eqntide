# Spec Delta

## MODIFIED Requirements

### Requirement: Full-width secondary tab layouts
The desktop application SHALL render the **Batch DOCX**, **Settings**, and **About** views at the full available central-panel width, using full-width card surfaces for Settings and About and a full-width toolbar, queue workspace, and fixed footer for Batch DOCX without horizontal auto-shrinking or left-clustering.

#### Scenario: Settings cards and scrollbars span the full window width
- **WHEN** the user opens the **Settings** tab at the supported minimum window size or wider
- **THEN** all setting section cards (`Appearance`, `App background`, `Startup focus`, and palette shortcuts) and the vertical scroll area expand to match the full available central-panel width

#### Scenario: About metadata renders inside a full-width card
- **WHEN** the user opens the **About** tab at the supported minimum window size or wider
- **THEN** the application logo, version, description, and metadata render inside the first full-width card aligned with the central-panel width
- **AND** author, license, and the repository hyperlink form the third row below the description in the text column to the right of the logo, wrapping when needed and preserving their assigned theme-aware icons

#### Scenario: Batch DOCX controls and empty state fill the central panel width
- **WHEN** the user opens the **Batch DOCX** tab with no files queued or with files queued
- **THEN** the input toolbar and queue workspace span the available central-panel width, the queue consumes the remaining workspace height, and batch configuration and conversion actions remain visible in a fixed footer
- **AND** an empty queue leaves the workspace below the input toolbar blank without presentation controls or permanent guidance; transient drag guidance covers the toolbar and the full queue workspace while leaving Back, footer, and status bar uncovered; a populated queue shows only the folder tree and scrolls internally without moving the toolbar or footer

#### Scenario: About uses three cohesive cards matching Settings
- **WHEN** the user views **About** in Light or Dark mode with a Solid or Image background
- **THEN** exactly three full-width cards appear vertically in this order: application information, **Updates**, and **Support & error reports**
- **AND** card fills, corner radii, padding, and vertical gaps match Settings cards, without an enclosing card or separator lines between cards
- **AND** each section heading appears once, with update controls and any check results contained in **Updates**
- **AND** one repository hyperlink remains in application information and one **Report an Issue on GitHub** action remains in **Support & error reports**, serving their distinct destinations

#### Scenario: Support groups issue reporting with the report folder
- **WHEN** the user views the **Support & error reports** card
- **THEN** the resolved folder path appears directly below the card heading without an additional **Error report folder** subheading, followed by **Open folder**, **Choose folder…**, and **Reset default** actions in that order, with **Report an Issue on GitHub** below the folder controls
- **AND** the path indicates when the default directory is active, wraps within the card for long paths, and the action row wraps when needed without horizontal overflow
- **AND** folder controls appear only in this card, without a separate duplicate **Support** or **Error Reports** section

#### Scenario: About cards remain accessible when content grows
- **WHEN** long metadata, a long report path, or inline update feedback makes **About** exceed the available height
- **THEN** all three cards remain aligned to the available content width and accessible through the page's vertical scrolling without overlapping each other or the navigation controls
- **AND** when the content fits, the page uses the full viewport width and shows no vertical scrollbar, including immediately after returning from Settings

### Requirement: Consistent Tabler icons for navigation and secondary views
The desktop application SHALL render Tabler UI icons across primary navigation, batch document conversion controls, and About metadata using theme-aware tinting while preserving existing button height tiers (`30px`, `24px`) and full-width secondary card layouts.

#### Scenario: Status bar navigation, Back buttons, Batch DOCX actions, and About metadata show assigned icons
- **WHEN** the user navigates between the editor, **Batch DOCX**, **Settings**, and **About** views
- **THEN** the status bar navigation buttons display `file-type-docx`, `settings`, and `info-circle`, and the **Back** buttons display `chevron-left` in both themes
- **AND** the **Batch DOCX** actions display `file` for **Add files…**, `folder` for **Add folder…**, `arrows-left-right` for **Convert N files**, `folder-open` for **Open folder**
- **AND** the **About** metadata rows display `user` for **Author**, `license` for **License**, and `brand-github` for **GitHub**

#### Scenario: Batch DOCX empty queue shows controls without a drop zone
- **WHEN** the user opens **Batch DOCX** with no files queued and no external file/folder drag is active
- **THEN** the view displays the input toolbar, disabled queue selection actions, and batch footer without an empty drop-zone frame or a `file-upload` icon
- **AND** presentation switches are absent in both empty and populated states, and the `file-upload` icon and drag instructions appear only in the transient toolbar-and-queue overlay during an eligible external drag

### Requirement: Borderless chrome with preserved region dividers, tree lines, and indicator strokes
The desktop application SHALL omit card, canvas, LaTeX box, modal, popup, thumbnail, progress-bar, status-bar outer box, and idle/hovered/selected control borders, relying on layered Ayu neutral fills while preserving structural region dividers, Batch DOCX tree lines, Equation Canvas dashed placeholders, functional widget indicators, and the temporary Batch DOCX drop-target outline.

#### Scenario: Editor and secondary tabs render region divider lines without card, canvas, or button borders
- **WHEN** the user views the **Editor**, **Batch DOCX**, **Settings**, or **About** tab in either Light mode or Dark mode (Solid or Image background)
- **THEN** the sidebar vertical divider, top palette panel bottom horizontal divider, footer horizontal divider, status-bar top horizontal divider, and section separators render cleanly over panel fills while no status-bar outer box, card border, Equation Canvas / LaTeX box outer border, progress bar outer border, or idle/hovered/selected button/dropdown border is drawn, except for the temporary Batch DOCX drop-target outline during an eligible external drag; distinct layered surface and control fills keep every region and control clearly legible

#### Scenario: Batch DOCX folder tree preserves internal hierarchy and row lines
- **WHEN** the user views queued items in **Batch DOCX** in its sole folder-tree presentation
- **THEN** the outer list card renders without a border while the internal horizontal row dividers and vertical/horizontal folder hierarchy connector lines continue to render normally

#### Scenario: Hovering and selecting controls transitions fill colors without borders
- **WHEN** the user hovers over enabled controls or selects sidebar categories, status bar view buttons, footer target buttons, Settings toggles, or `ComboBox` rows
- **THEN** background and foreground tones update cleanly without painting hover or selection border strokes

#### Scenario: Checkbox, radio, slider, placeholder, and bridge indicators stay visible
- **WHEN** checkboxes, empty canvas placeholders (`□`), or the disconnected status-bar bridge icon render
- **THEN** checkbox squares, dashed canvas placeholder outlines, and the hollow disconnected bridge circle remain clearly visible

### Requirement: Batch workspace and footer follow desktop shell geometry
Batch DOCX SHALL use existing Ayu surface and accent roles, Tabler icons, 6px control and 8px surface radii, 4px spacing increments, and 30px standard / 24px compact controls. Its fixed footer SHALL show only batch configuration and conversion actions, including during Office sessions. The supported minimum viewport SHALL keep toolbar, queue actions, status text, and footer accessible.

#### Scenario: Minimum window retains the batch workspace and controls
- **WHEN** Batch DOCX renders at 1058 x 570 logical pixels with either target and Auto or Fixed font sizing without an active external drag
- **THEN** input additions, selection actions, folder tree, status bar summary, and the entire footer remain visible without horizontal clipping or overlap
- **AND** long paths and diagnostics remain bounded and only the queue content scrolls when rows exceed the available space

#### Scenario: Back row follows the shared secondary-view convention
- **WHEN** the user opens Batch DOCX with an empty or populated queue
- **THEN** the top navigation row displays the existing Back action alone, with no Batch DOCX heading or other page title beside it

#### Scenario: Batch footer replaces editor controls during Office sessions
- **WHEN** the user opens Batch DOCX from an active Office editing session
- **THEN** a single batch footer appears without editor target, Zoom, or Save controls
- **AND** returning to Editor restores its footer and preserves the session, unsaved equation, and LaTeX draft

#### Scenario: Shared visual roles work with theme and background choices
- **WHEN** Batch DOCX renders in Light or Dark mode with Solid or Image backgrounds and default or adaptive accent
- **THEN** toolbar, queue, footer, selection indicators, status text, and disabled controls use the corresponding shared surface, opacity, foreground, and accent roles
- **AND** Clear all uses a secondary neutral style, consistent with the adjacent selection actions

#### Scenario: Input actions share one aligned card
- **WHEN** Batch DOCX renders at the supported minimum size or larger without an active external drag
- **THEN** Add files and Add folder are left-aligned in the input card while Select all, Deselect all, and Clear all are right-aligned on the same row in that order
- **AND** no selected-count caption or separate progress panel consumes workspace height

## ADDED Requirements

### Requirement: Compact two-state Batch workspace overlay
During an eligible external file/folder drag, one temporary overlay SHALL cover the toolbar, inter-card gap, and full queue workspace. It SHALL use 8px rounding, a 1px inset outline, and a centered single-line instruction beside a 20px theme-tinted `file-upload` icon with an 8px gap. Covered controls and list content SHALL be concealed and noninteractive. Back, footer, and status bar SHALL remain uncovered.

#### Scenario: Guidance directs a pointer outside the workspace
- **WHEN** a drag enters the Batch DOCX window over Back, footer, status bar, or an outer margin
- **THEN** the workspace shows `Drop DOCX files or folders here` beside the supplied file-upload artwork, centered across the combined toolbar-and-queue area
- **AND** a subtle dashed accent outline and a theme-appropriate accent fill identify the destination without showing underlying buttons, rows, tree guides, or scrollbars

#### Scenario: Pointer inside the workspace signals readiness
- **WHEN** the current drag position is over the toolbar, list, list scrollbar, inter-card gap, or empty workspace below the toolbar
- **THEN** the overlay text becomes `Release to add files`, its accent tint becomes stronger, and its outline becomes solid
- **AND** moving to Back, footer, status bar, or an outer margin while staying in the window restores the guidance text, subdued fill, and dashed outline

#### Scenario: Overlay covers the workspace without moving content
- **WHEN** the overlay appears, changes state, or disappears with an empty or populated queue
- **THEN** the workspace bounds, toolbar bounds, queue origin, and footer geometry remain unchanged
- **AND** all covered toolbar and tree controls, including list scrollbars and output/detail actions, cannot be activated by pointer or keyboard until the overlay is hidden
- **AND** queue selections, results, scroll position, and keyboard focus are retained for restoration
- **AND** no extra layout panel, title, subtitle, or full-window overlay is introduced

#### Scenario: Both themes and supported renderers retain readable guidance
- **WHEN** the overlay renders in Light or Dark mode with Solid or Image background, default or adaptive accent, at the minimum viewport and integer or fractional display scale
- **THEN** the icon, text, and outline remain legible and contained within the combined workspace
- **AND** the outline follows the fill's outer rounded edge without an exposed fill rim or mismatched corner radius at integer or fractional scale
- **AND** hardware and software renderers display the same artwork and state feedback while Back, footer, and status bar remain visible

#### Scenario: Light overlay stays bright over translucent image surfaces
- **WHEN** the workspace overlay renders in Light mode with Solid or Image background and default or adaptive accent
- **THEN** its opaque background uses a pale accent tint on white, with a slightly stronger tint in the Ready state
- **AND** reducing background surface opacity does not darken the overlay or reveal covered controls

### Requirement: Balanced Batch workspace padding
Batch DOCX SHALL use 12px left/right workspace margins, 12px separation below the Back row and above the footer, an 8px toolbar-to-list gap, and 12px inner padding in both cards. The overlay SHALL share the resulting workspace bounds and retain a 12px safe content inset. Empty and populated queues SHALL use the same workspace bounds at a given viewport size. Overlay transitions SHALL preserve these measurements.

#### Scenario: Idle workspace aligns with navigation and footer
- **WHEN** Batch DOCX renders at the supported minimum viewport or a larger size without an active external drag
- **THEN** toolbar and list share left/right edges 12 logical pixels inside the content edges, and the workspace starts 12 logical pixels below Back and ends 12 logical pixels above the footer
- **AND** the toolbar-to-list gap is 8 logical pixels and each card has 12 logical pixels of inner padding, with no doubled parent/child spacing

#### Scenario: Empty and populated overlays share full-height geometry
- **WHEN** a drag enters Batch DOCX with an empty or populated queue at the same viewport size
- **THEN** the overlay fills the same complete workspace rectangle, including the blank area below an empty toolbar and the gap between populated cards
- **AND** its instruction group is centered within a 12px safe content inset without moving Back or footer
