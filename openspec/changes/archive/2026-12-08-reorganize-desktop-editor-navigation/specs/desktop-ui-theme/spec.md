# Desktop UI theme delta

## ADDED Requirements

### Requirement: Sidebar category selection with contrasting text and icons
The selected sidebar category button SHALL highlight using a borderless tinted accent background paired with contrasting accent foreground text and Tabler icons in both Light and Dark modes.

#### Scenario: Selected sidebar category keeps icon and label contrast in Light and Dark modes
- **WHEN** a sidebar category button is selected in either Light mode or Dark mode
- **THEN** the button displays a borderless tinted accent background and its label and Tabler icons use the matching high-contrast foreground accent color

#### Scenario: Idle unselected sidebar buttons blend into the panel
- **WHEN** a category button is unselected and the pointer is outside it
- **THEN** its background is transparent
- **AND** hovering the enabled button displays the standard hover fill without changing its size or padding

### Requirement: Minimum window and Equation Canvas layout
The desktop application SHALL launch at its supported minimum inner size. That size SHALL fit the full sidebar, padded three-row palette, fixed-height LaTeX source, and complete single-row editor footer in standalone and Office mode. The Equation Canvas SHALL use the remaining space with uniform `8px` vertical gaps to the palette and LaTeX source, and the LaTeX source SHALL have a matching gap to the footer.

#### Scenario: Default launch opens with balanced canvas height
- **WHEN** the desktop application opens with its default viewport configuration
- **THEN** its inner size matches the supported minimum of `1058 x 570` logical pixels, the top palette panel reserves `8px` top and bottom padding around its three-row tile grid, and the LaTeX source panel reserves its fixed `88px` height (`80px` input below an `8px` top gap)
- **AND** the Equation Canvas fills the remaining central area with uniform `8px` vertical spacing below the palette divider, above the LaTeX source box, and below the LaTeX source box to the footer divider

#### Scenario: The complete editor footer fits at the minimum size
- **WHEN** the editor is displayed at the supported minimum window size in a standalone or Office session
- **THEN** the target options, numeric controls, history buttons and right-aligned **Save MathML** or **Save & Return to Document** button fit on one row without clipping or overlapping

### Requirement: Consistent Tabler icon assignments across desktop views
The desktop application SHALL render Tabler UI icons across primary navigation, editor history controls, batch document conversion controls, and About metadata using theme-aware tinting while preserving existing button height tiers (`30px`, `24px`) and full-width secondary card layouts.

#### Scenario: Footer Undo and Redo controls display themed Tabler icons
- **WHEN** the editor footer renders in Light or Dark mode
- **THEN** the **Undo** and **Redo** buttons display `arrow-back-up` and `arrow-forward-up` icons tinted to match enabled or disabled theme foreground contrast at the `30px` standard button height

#### Scenario: Status bar navigation, Back buttons, Batch DOCX actions, and About metadata show assigned icons
- **WHEN** the user navigates between the editor, **Batch DOCX**, **Settings**, and **About** views
- **THEN** the status bar navigation buttons display `file-type-docx`, `settings`, and `info-circle`, and the **Back** buttons display `chevron-left` in both themes
- **AND** the **Batch DOCX** actions display `file` for **Add DOCX files…**, `folder` for **Add folder…**, `arrows-left-right` for **Convert**, `folder-open` for **Open output folder**, and `file-upload` for the empty drop zone
- **AND** the **About** metadata rows display `user` for **Author**, `license` for **License**, and `brand-github` for **GitHub**

## MODIFIED Requirements

### Requirement: Technical corner radii and harmonized spacing
The desktop application SHALL use two consistent corner-radius tiers (`6px` for interactive controls and inputs, `8px` for canvas, cards, modals, and popups) and a `4px`-based spacing and margin scale while keeping all sidebar controls visible and the palette within three rows at the supported minimum window size.

#### Scenario: Controls and surfaces follow the two-tier radius scale
- **WHEN** buttons, sliders, text inputs, palette tiles, sidebar items, cards, and the equation canvas are displayed
- **THEN** controls share the `6px` corner radius and surface containers share the `8px` corner radius without ad-hoc radius overrides

#### Scenario: Minimum window layout preserves full sidebar and three-row palette visibility
- **WHEN** the application is rendered at the supported minimum window size
- **THEN** harmonized panel padding and control spacing keep all sidebar buttons unclipped without vertical scrolling and keep the palette within three rows

### Requirement: Unified hover, active, and disabled interaction feedback
All interactive controls, including primary and secondary buttons, sidebar category buttons, palette items, status bar navigation and footer target option buttons, checkboxes, level-fill controls, and combo boxes, SHALL use unified borderless hover and press fill feedback without expanding widget bounds on hover and SHALL display a pointing-hand cursor on hover when enabled.

#### Scenario: Hovering enabled controls applies consistent surface and cursor feedback
- **WHEN** the user moves the pointer over any enabled button, sidebar item, palette button, status bar navigation or footer target option button, checkbox, level-fill box, or combo box
- **THEN** the control transitions smoothly in background fill tone without painting a border stroke or growing in size and shows a pointing-hand cursor

#### Scenario: Disabled controls suppress interactive hover styling
- **WHEN** a control is disabled during busy states or unparsed LaTeX source drafts
- **THEN** it renders in a muted non-interactive state and does not show active hover emphasis

### Requirement: Uniform button typography and height tiers
The desktop application SHALL use a consistent `30px` standard height for footer controls and Settings opacity controls and a `24px` compact height with non-zero vertical padding for inline actions. Labeled controls SHALL use consistent UI typography.

#### Scenario: Footer controls and Save button align at standard button height
- **WHEN** the editor footer is rendered in either standalone or Office mode
- **THEN** the **MathType**, **OMML**, **Save**, **Undo**, **Redo**, **Font size**, and **Zoom** controls share the `30px` standard control height, and text controls use consistent button font sizing

#### Scenario: Compact inline controls avoid collapsed zero-padding text buttons
- **WHEN** contextual matrix controls (`+ row`, `− row`, `+ col`, `− col`) or status bar action buttons (`Retry`, `Next session`) are displayed
- **THEN** they render at the `24px` compact button height with balanced vertical padding and the same UI text family scale

### Requirement: Full-width secondary tab layouts
The desktop application SHALL render the **Batch DOCX**, **Settings**, and **About** views at the full available central-panel width, framing their primary sections in full-width card surfaces without horizontal auto-shrinking or left-clustering.

#### Scenario: Settings cards and scrollbars span the full window width
- **WHEN** the user opens the **Settings** tab at the supported minimum window size or wider
- **THEN** all setting section cards (`Appearance`, `App background`, `Startup focus`, and palette shortcuts) and the vertical scroll area expand to match the full available central-panel width

#### Scenario: About metadata renders inside a full-width card
- **WHEN** the user opens the **About** tab at the supported minimum window size or wider
- **THEN** the application summary, divider, and metadata grid render inside a full-width card surface aligned with the central-panel width

#### Scenario: Batch DOCX controls and empty state fill the central panel width
- **WHEN** the user opens the **Batch DOCX** tab with no files queued or with files queued
- **THEN** the batch control bar sits inside a full-width card surface, and the drop-zone empty state or scrollable file list spans the matching full central-panel width

### Requirement: Footer Font size and Zoom level-fill controls with wheel adjustment
The editor footer SHALL place labeled **Zoom** and **Font size** level-fill boxes side by side, support drag, numeric entry, and hover-wheel adjustment, and disable them during modal or busy states while keeping them enabled during dirty LaTeX typing.

#### Scenario: Footer numeric controls preserve sizing, ranges, steps, and disabled gating
- **WHEN** the editor footer renders or handles input while idle, busy, displaying a modal, or accepting dirty LaTeX input
- **THEN** the editor footer renders **Zoom** (`150%..=400%` in `10%` steps, without a Reset button) beside **Font size** (`6.0..=72.0 pt` in `1 pt` steps) with external labels, `30px` height, and `6px` corner radius
- **AND** both controls are disabled during modal or busy states and remain enabled during dirty LaTeX typing, while **Undo**, **Redo**, and **Save** are disabled during dirty LaTeX typing
- **AND** both boxes omit right-side spinner arrows, paint a proportional soft-accent left fill behind centered text, and support horizontal drag, direct numeric entry, and hover mouse-wheel stepping

#### Scenario: Footer renders Zoom beside Font size without Reset or Settings Canvas zoom card
- **WHEN** the desktop application renders in Light or Dark mode at the supported minimum window size or larger
- **THEN** **Zoom** (`200%` by default) sits beside **Font size** on the single footer row with external `Font size` and `Zoom` labels, no Reset button, and no `Canvas zoom` card in **Settings**

#### Scenario: Font size and Zoom boxes paint a proportional soft-accent left fill without spinner arrows
- **WHEN** **Font size** (`6.0..=72.0 pt`) and **Zoom** (`150%..=400%`) render in idle, hovered, or disabled states
- **THEN** each `30px`-tall `6px`-rounded box paints its neutral track fill (`control_bg`, `control_hover_bg` on hover, or `control_disabled_bg` when disabled), fills the left `(value - min) / (max - min)` fraction with a soft blended accent tint (muted when disabled) behind centered `text_primary` / `text_disabled` text, omits right-side up/down spinner arrows, and keeps a `1px` accent border when focused for text entry

#### Scenario: Dragging, typing, and hovering with mouse wheel adjust Font size and Zoom consistently
- **WHEN** the user drags horizontally, clicks to type a value, or scrolls the mouse wheel while hovering over an enabled **Font size** or **Zoom** box (outside active text-edit mode, including during dirty LaTeX typing)
- **THEN** horizontal dragging adjusts **Font size** in `1 pt` steps (`4.0 / width` speed) and **Zoom** in `10%` (`0.1`) steps (`1.0 / width` speed), and mouse wheel scrolling steps **Font size** by `±1 pt` and **Zoom** by `±10%` clamped to valid bounds
- **AND** **Undo**, **Redo**, and **Save** stay disabled during dirty LaTeX typing, and opening a modal disables the entire footer

### Requirement: Prompt hover tooltips for icon-only controls
The desktop application SHALL show hover tooltips for icon-only controls after a `0.2s` delay.

#### Scenario: Hovering over an icon-only control reveals its tooltip quickly
- **WHEN** the user hovers over an icon-only palette item or footer button with a tooltip
- **THEN** its tooltip appears after a `0.2s` delay

### Requirement: Borderless chrome with preserved region dividers, tree lines, and indicator strokes
The desktop application SHALL omit card, canvas, LaTeX box, modal, popup, thumbnail, progress-bar, status-bar outer box, and idle/hovered/selected control borders, relying on layered Ayu neutral fills while preserving structural region dividers, Batch DOCX tree lines, Equation Canvas dashed placeholders, and functional widget indicators.

#### Scenario: Editor and secondary tabs render region divider lines without card, canvas, or button borders
- **WHEN** the user views the **Editor**, **Batch DOCX**, **Settings**, or **About** tab in either Light mode or Dark mode (Solid or Image background)
- **THEN** the sidebar vertical divider, top palette panel bottom horizontal divider, footer horizontal divider, status-bar top horizontal divider, and section separators render cleanly over panel fills while no status-bar outer box, card border, Equation Canvas / LaTeX box outer border, progress bar outer border, or idle/hovered/selected button/dropdown border is drawn, and distinct layered surface and control fills keep every region and control clearly legible

#### Scenario: Batch DOCX Folder tree and File tree preserve internal hierarchy and row lines
- **WHEN** the user views queued items in **Batch DOCX** under either **Folder tree** or **File tree** mode
- **THEN** the outer list card renders without a border while the internal horizontal row dividers and vertical/horizontal folder hierarchy connector lines continue to render normally

#### Scenario: Hovering and selecting controls transitions fill colors without borders
- **WHEN** the user hovers over enabled controls or selects sidebar categories, status bar view buttons, footer target buttons, Settings toggles, or `ComboBox` rows
- **THEN** background and foreground tones update cleanly without painting hover or selection border strokes

#### Scenario: Checkbox, radio, slider, placeholder, and bridge indicators stay visible
- **WHEN** checkboxes, empty canvas placeholders (`□`), or the disconnected status-bar bridge icon render
- **THEN** checkbox squares, dashed canvas placeholder outlines, and the hollow disconnected bridge circle remain clearly visible

## REMOVED Requirements

### Requirement: Tinted-accent selection state with contrasting icons
**Reason**: The sidebar no longer contains secondary view tabs with a selected state.
**Migration**: Use the sidebar category selection and global status bar navigation requirements.

### Requirement: Compact default window and Equation Canvas sizing
**Reason**: The previous fixed window size cannot fit the single-column sidebar at the preserved row height.
**Migration**: Use the minimum inner size verified against the full sidebar and the standalone and Office footers.

### Requirement: Consistent Tabler UI iconography across desktop views
**Reason**: The secondary view icons now appear in the global status bar.
**Migration**: Use the icon assignments for status bar navigation, history actions, and secondary views.
