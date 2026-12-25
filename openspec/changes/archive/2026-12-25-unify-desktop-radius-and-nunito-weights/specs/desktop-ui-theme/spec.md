## ADDED Requirements

### Requirement: Multi-weight Nunito UI typography hierarchy
The desktop application SHALL use static **Nunito** fonts (`Regular` and `Medium`) with `STIXTwoText-Regular` and `STIXTwoMath-Regular` fallbacks for proportional UI text, retaining `JetBrains Mono NL` for monospace text and `Nunito-Bold` for offline SVG icon generation, with `Medium` (`500`) as the highest UI font weight. Headings, section titles, and emphasized labels SHALL stand out visually above buttons, body copy, and captions across `en`, `vi`, and `ru`.

#### Scenario: Headings, section titles, and emphasized labels use Medium weight above Regular buttons and body copy
- **WHEN** the desktop application renders the **Editor**, **Batch DOCX**, **Settings**, **About**, or any centered modal or standalone dialog in Light or Dark mode
- **THEN** modal and About headings (`TextStyle::Heading`) render in `Nunito Medium` (`18px`), card section headings and emphasized labels (such as Batch folder names and dialog emphasis labels) render in `Nunito Medium` (`13.5px` for card section titles, `13px` for inline emphasized labels), buttons, dropdowns, sidebar items, drag controls, and body copy (`TextStyle::Button` and `TextStyle::Body`) render in `Nunito Regular` (`13px`), secondary captions and hints (`TextStyle::Small`) render in `Nunito Regular` (`11.5px`), and monospace code/LaTeX text (`TextStyle::Monospace`) renders in `JetBrains Mono NL` (`13px` or synchronized `latex_font_pt`)

#### Scenario: Multi-language UI strings and mathematical fallback glyphs stay crisp across shipped locales
- **WHEN** the user switches the desktop interface between English (`en`), Vietnamese (`vi`), and Russian (`ru`), or views labels and tooltips containing mathematical symbols
- **THEN** Vietnamese diacritics and Cyrillic characters render natively in the active `Nunito` weight without clipping or layout overflow at `1058 x 570`, and mathematical glyphs not present in `Nunito` fall back cleanly to `STIXTwoText-Regular` / `STIXTwoMath-Regular`

#### Scenario: Bundled font assets contain required Nunito weights, JetBrains Mono, and STIX files
- **WHEN** the desktop application and native packages are built or staged
- **THEN** `assets/fonts/Nunito/` contains only `Nunito-Regular.ttf`, `Nunito-Medium.ttf`, `Nunito-Bold.ttf`, and `OFL.txt` (SIL OFL 1.1), and `NOTICE` credits the bundled Nunito weights

### Requirement: Five-tier technical corner radii and harmonized spacing
The desktop application SHALL use a five-tier concentric corner-radius scale (`2px` micro, `4px` compact/nested, `6px` standard control, `8px` surface/card/popup, and `10px` modal) paired with a `4px`-based spacing and margin scale while keeping all sidebar controls visible and the palette within three rows at the supported minimum window size.

#### Scenario: Controls, nested containers, surfaces, and modals follow the five-tier concentric radius scale
- **WHEN** checkboxes, compact buttons, popup lists, standard buttons, inputs, palette tiles, sidebar items, cards, the Equation canvas, the LaTeX source box, and centered modals are displayed
- **THEN** Equation canvas overlays and custom icon strokes use `2px`; checkboxes, `24px` compact buttons, Batch `24px` icon hover squares, shortcut keycap badges, the caret `Math`/`Text` mode pill, and popup list items use `4px` (nesting concentrically inside `8px` popup frames); standard `28–34px` controls, inputs, palette tiles, sidebar rows, thumbnails, Batch row hover fills, and nested Shortcuts list containers use `6px`; the Equation canvas, LaTeX source box, cards, anchored popup frames, Batch drop overlay, and About logo share `8px`; and centered modals use `10px` without ad-hoc radius overrides

#### Scenario: Minimum window layout preserves full sidebar and three-row palette visibility
- **WHEN** the application is rendered at the supported minimum window size
- **THEN** harmonized panel padding and control spacing keep all sidebar buttons unclipped without vertical scrolling and keep the palette within three rows

## MODIFIED Requirements

### Requirement: Batch workspace and footer follow desktop shell geometry
Batch DOCX SHALL use existing Ayu surface and accent roles, Tabler icons, the shared five-tier corner-radius scale, `4px` spacing increments, and `30px` standard / `24px` compact controls. Its fixed footer SHALL show only batch configuration and conversion actions, including during Office sessions, while keeping toolbar, queue actions, status text, and footer accessible at the minimum viewport.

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
- **AND** `24px` compact actions and `24px` icon hover squares use `4px` rounding, `30px` controls and row hover fills use `6px` rounding, cards and the drag overlay use `8px` rounding, and Clear all uses a secondary neutral style consistent with adjacent selection actions

#### Scenario: Input actions share one aligned card
- **WHEN** Batch DOCX renders at the supported minimum size or larger without an active external drag
- **THEN** Add files and Add folder are left-aligned in the input card while Select all, Deselect all, and Clear all are right-aligned on the same row in that order
- **AND** no selected-count caption or separate progress panel consumes workspace height

### Requirement: Inset Batch icons with uniform hover squares
Batch tree rows SHALL reserve an 8px left inset before the icon grid, with tree guides aligned to that grid. Chevron, checkbox, and folder/file icon hover backgrounds SHALL be 24px square with the shared `4px` compact corner radius. Decorative icons SHALL retain their existing non-clickable behavior.

#### Scenario: Hovering the first icon leaves a visible left inset
- **WHEN** the pointer hovers over a root disclosure icon
- **THEN** its hover square remains 8px inside the row hover background without touching the left edge
- **AND** tree guides and descendant icon columns share the same inset

#### Scenario: All leading icons use equal hover squares
- **WHEN** the pointer moves between a row's chevron, checkbox, and folder/file icon
- **THEN** each uses the same 24px square hover background with `4px` corner rounding without shifting artwork or names
- **AND** decorative-icon activation does not change selection or expansion

### Requirement: Standalone Save split button and upward format popup styling
The standalone footer split Save button and its upward format popup SHALL follow the desktop theme's corner-radius tiers, accent feedback, and popup list styling used by Pinned Formulas and Equation canvas LaTeX command completion.

#### Scenario: Split Save button renders unified primary segments with independent hover
- **WHEN** the standalone split Save button renders in Light or Dark mode (including custom background accent themes)
- **THEN** both segments share the `30px` standard button height with `6px` rounded outer corners, square inner meeting edges separated by a `1px` vertical divider, the bundled `caret-down.svg` when closed or `caret-up.svg` when open on the right segment, and independent primary-accent hover/active fill feedback (with both segments adopting disabled styling together when saving is unavailable)

#### Scenario: Format popup matches Pinned Formulas and command completion styling
- **WHEN** the standalone save format popup opens above the split button
- **THEN** it renders in a standard `8px`-rounded themed popup frame positioned `6px` above and right-aligned with the split button
- **AND** each format option row uses concentric `4px` rounded selectable corners, uniform popup row spacing, tinted-accent selection fill (`selected_bg` / `selected_hover_bg` / `selected_fg`) for the active format, and borderless neutral hover feedback (`control_hover_bg`) with a pointing-hand cursor for inactive formats

### Requirement: Consistent desktop dropdown indicators and spacing
The desktop app SHALL use the supplied Tabler carets and shared spacing for Batch DOCX Target and Size, the Keyboard Shortcuts category filter, the Matrix fence selector and the standalone Save format menu. Each control SHALL retain its width and theme colors.

#### Scenario: Closed and disabled dropdowns
- **WHEN** any of the five controls renders with its list closed, including while disabled
- **THEN** it shows exactly one 16px `caret-down.svg` centered in a trailing 30px square within a 30px high control with the same leading label padding as Save
- **AND** a disabled control cannot open its list

#### Scenario: Opening a dropdown
- **WHEN** a user opens any of the five lists
- **THEN** the 16px caret points toward the visible list using `caret-up.svg` above the button and `caret-down.svg` below it, without moving the text or resizing the button
- **AND** the popup has an `8px` corner radius, concentric `4px` option corners and the same row spacing as Save, with a `6px` gap from the trigger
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

## REMOVED Requirements

### Requirement: Technical corner radii and harmonized spacing
**Reason**: Replaced by the five-tier concentric corner-radius scale (`2px` / `4px` / `6px` / `8px` / `10px`) to fix mismatches between sibling surfaces (Equation canvas vs LaTeX source box), modals vs small pills, checkboxes, and nested popup items.
**Migration**: Use the `Five-tier technical corner radii and harmonized spacing` requirement.
