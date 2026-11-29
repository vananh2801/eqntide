## ADDED Requirements

### Requirement: Prompt hover tooltips for icon-only controls
The desktop application SHALL configure `egui`'s tooltip delay to `0.2s` so hover labels on icon-only sidebar category tiles and palette items appear promptly during visual scanning without cluttering buttons with text labels.

#### Scenario: Hovering over an icon-only control reveals its tooltip quickly
- **WHEN** `ThemeTokens::apply_style_with_accent` configures the `egui::Context` style
- **THEN** `style.interaction.tooltip_delay` is set to `0.2` seconds

## MODIFIED Requirements

### Requirement: Bounded vertically scrollable LaTeX source box
The desktop application SHALL render the LaTeX source editor inside a fixed-height container (`88px` panel / `80px` input height below the `8px` top gap) with internal vertical scrolling so multi-line LaTeX input never overflows into the Equation Canvas or clips beneath the footer, and SHALL display a muted `Type LaTeX here…` placeholder hint rendered in the monospace editor font (`JetBrains Mono NL`) at the synchronized `latex_font_pt` size when the LaTeX buffer is empty.

#### Scenario: Empty LaTeX source box shows muted hint text
- **WHEN** the LaTeX source buffer is empty
- **THEN** the LaTeX source editor displays a muted `"Type LaTeX here…"` hint in `FontId::monospace(latex_font_pt)` (scaling on `Ctrl+Wheel`) inside the `80px` input without changing the container height or persisting into exported LaTeX

#### Scenario: Entering multiple newlines keeps LaTeX source bounded and scrollable
- **WHEN** the user presses `Enter` multiple times inside the LaTeX source box so the text exceeds the visible rows
- **THEN** the LaTeX source container keeps its fixed height without overlapping the Equation Canvas above or clipping beneath the footer below, and scrolls vertically to keep the active lines accessible

#### Scenario: LaTeX source scrollbar adapts to the active canvas preset
- **WHEN** the user enters multi-line content in the LaTeX source box under any Light or Dark mode canvas preset
- **THEN** the LaTeX source container and its vertical scrollbar use the active canvas preset colors for legible contrast

### Requirement: App background customization controls in Settings
The **Settings** view SHALL place **Appearance** (**Light** / **Dark** theme selector) and **App background** in separate full-width cards, where the **App background** card always shows the **Solid** / **Image** selectable mode toggle styled identically to **Light** / **Dark**, hides all image-specific sub-controls whenever **Solid** mode is active, and reveals those image sub-controls only when **Image** mode is selected: a vertically centered row with the `72×48` rounded thumbnail and `Choose image…` / `Clear` buttons (without filename or mode labels beside the thumbnail), a **Match accent color to background** checkbox, a `1%`-stepped **Overlay opacity** level-fill `DragValue` row (`38%..=100%`, `220px` wide × `30px` high), and directly below it a `1%`-stepped **Canvas opacity** level-fill `DragValue` row (`38%..=100%`, `220px` wide × `30px` high, defaulting to `100%`), both level-fill controls displaying their percentage centered inside the `6px`-rounded box (without a slider handle or external right-hand `%` label), painting proportional soft-accent left fills `(value - 38%) / (100% - 38%)`, and supporting horizontal drag and direct numeric entry while ignoring mouse-wheel scroll events so vertical Settings scrolling never conflicts with adjusting opacity, without displaying multi-option Equation Canvas preset pickers.

#### Scenario: Multi-row App background layout and vertical canvas preset ordering
- **WHEN** the user views **Settings** with **Image** mode active
- **THEN** **Appearance** (**Light** / **Dark**) and **App background** (**Solid** / **Image**, vertically centered `72×48` thumbnail + `Choose image…` + `Clear`, **Match accent color to background**, `220px` **Overlay opacity** level-fill box, and `220px` **Canvas opacity** level-fill box below **Overlay opacity**) render as separate full-width cards with no filename/mode text next to the thumbnail, no external `%` text to the right of the opacity bars, and no canvas preset picker rows below

#### Scenario: Solid mode hides image customization sub-controls in App background
- **WHEN** the user views **Settings** with **App background** set to **Solid** (with or without a previously imported image stored)
- **THEN** the **App background** card renders only its heading and the **Solid** / **Image** mode buttons, hiding the thumbnail row, `Choose image…`, `Clear`, **Match accent color to background**, **Overlay opacity**, and **Canvas opacity** controls

#### Scenario: Toggling Solid and Image switches background without deleting the saved image
- **WHEN** a custom background image is loaded and the user clicks **Solid** and then clicks **Image**
- **THEN** clicking **Solid** switches immediately to the opaque Ayu solid theme (with opaque Equation Canvas and LaTeX source fills) and collapses the image sub-controls while preserving the saved image reference, and clicking **Image** restores the wallpaper, `Canvas opacity` translucency, and the image sub-controls without re-importing

#### Scenario: Selecting an image updates the live background immediately
- **WHEN** the user clicks **Choose image…** in **Settings** (or clicks **Image** when no background image is configured yet) and selects a valid `PNG`, `JPEG`, or `WebP` file
- **THEN** the application displays `Importing background image…` in the bottom status bar without freezing the UI thread, updates the thumbnail preview, switches to **Image** mode, applies the image and derived accent across the window immediately, and displays enabled **Clear**, **Match accent color to background**, **Overlay opacity**, and **Canvas opacity** controls

#### Scenario: Selecting an invalid or unreadable image file preserves previous state and reports status
- **WHEN** the user selects a corrupt or unsupported image file from the file dialog
- **THEN** the application does not crash or discard any previously working background and communicates the failure in the Settings status area or status bar

#### Scenario: Adjusting overlay opacity updates surface translucency in real time
- **WHEN** the user adjusts the **Overlay opacity** level-fill box (`38%..=100%` via horizontal drag or numeric entry) while **Image** mode has an active custom background, or scrolls the mouse wheel while hovering over the bar
- **THEN** adjusting via drag or numeric entry displays the exact percentage (`38%..=100%`) centered inside the `220×30px` bar, `panel_bg` and `card_bg` alphas equal that exact percentage (`0.38` at `38%` to `1.00` / `255` alpha at `100%`), and the theme-tinted `background_scrim` scales from `0%` (at `38%`) to `65%` (at `100%`) without showing scrim percentages on the bar while keeping `app_bg` transparent so open background areas and the thumbnail still show the image underneath, whereas mouse-wheel scrolling over the bar does not alter **Overlay opacity**

#### Scenario: Adjusting canvas opacity updates Equation Canvas and LaTeX box translucency in real time
- **WHEN** the user adjusts the **Canvas opacity** level-fill box (`38%..=100%` via horizontal drag or numeric entry) while **Image** mode has an active custom background, or scrolls the mouse wheel while hovering over the bar
- **THEN** adjusting via drag or numeric entry displays the exact percentage (`38%..=100%`) centered inside the `220×30px` bar and the **Equation Canvas** and **LaTeX source** box fill alphas equal that exact percentage (`0.38` at `38%` to `1.00` / `255` alpha at `100%`) without changing `panel_bg`, `card_bg`, or the window scrim, whereas mouse-wheel scrolling over the bar does not alter **Canvas opacity**

### Requirement: Modal workspace dimming and visible keyboard focus rings
When a desktop modal dialog or blocking operation disables the workspace, the **Equation Canvas** SHALL dim uniformly alongside the sidebar, palette, LaTeX source box, and footer—preserving full `1.0` canvas opacity only when editing is disabled solely by an unparsed `draft_dirty` LaTeX draft—and keyboard-focused buttons in both primary and secondary styles SHALL display a `1.0px` high-contrast focus border matching secondary button stroke thickness and distinct from their background fill.

#### Scenario: Equation Canvas dims alongside surrounding panels behind modals
- **WHEN** **Finish current equation** or **Custom matrix** is open over the editor view
- **THEN** the **Equation Canvas** does not override outer disabled dimming to `1.0` opacity and appears dimmed consistently with the palette, LaTeX source box, sidebar, and footer

#### Scenario: Equation Canvas remains full opacity during draft_dirty LaTeX typing
- **WHEN** no modal or `busy` operation is active and the user enters an incomplete LaTeX draft (`draft_dirty == true`)
- **THEN** the **Equation Canvas** keeps `1.0` opacity so the last valid equation preview remains crisp and legible

#### Scenario: Keyboard-focused primary and standard buttons show a distinct 1px focus border
- **WHEN** a primary button (`Save`) or standard button (`Discard`, `Cancel`) holds keyboard focus
- **THEN** it renders a clearly visible `1.0px` contrast focus stroke (`tokens.text_primary` in Dark mode / `tokens.primary_fg` in Light mode on primary buttons; `tokens.accent` on standard buttons) distinct from its background fill in both Light and Dark modes without increasing button height or border thickness relative to neighboring buttons

### Requirement: Footer Font size and Zoom level-fill controls with wheel adjustment
The editor footer SHALL render **Zoom** (`150%..=400%` in `10%` steps, without a Reset button) beside **Font size** (`6.0..=72.0 pt` in `1 pt` steps) with external labels, `30px` height, `6px` corner radius, and modal/`busy` disabled gating while remaining enabled during `draft_dirty` LaTeX typing (leaving `Undo`, `Redo`, and `Save` gated during `draft_dirty`). Both boxes SHALL omit right-side spinner arrows, paint a proportional soft-accent left fill behind centered text, and support horizontal drag, direct numeric entry, and hover mouse-wheel stepping.

#### Scenario: Footer renders Zoom beside Font size without Reset or Settings Canvas zoom card
- **WHEN** the desktop application renders in Light or Dark mode at `1056x560` or larger
- **THEN** **Zoom** (`200%` by default) sits beside **Font size** on the single footer row with external `Font size` and `Zoom` labels, no Reset button, and no `Canvas zoom` card in **Settings**

#### Scenario: Font size and Zoom boxes paint a proportional soft-accent left fill without spinner arrows
- **WHEN** **Font size** (`6.0..=72.0 pt`) and **Zoom** (`150%..=400%`) render in idle, hovered, or disabled states
- **THEN** each `30px`-tall `6px`-rounded box paints its neutral track fill (`control_bg`, `control_hover_bg` on hover, or `control_disabled_bg` when disabled), fills the left `(value - min) / (max - min)` fraction with a soft blended accent tint (muted when disabled) behind centered `text_primary` / `text_disabled` text, omits right-side up/down spinner arrows, and keeps a `1px` `tokens.accent` border when focused for text entry

#### Scenario: Dragging, typing, and hovering with mouse wheel adjust Font size and Zoom consistently
- **WHEN** the user drags horizontally, clicks to type a value, or scrolls the mouse wheel while hovering over an enabled **Font size** or **Zoom** box (outside active text-edit mode, including while `draft_dirty` is true)
- **THEN** horizontal dragging adjusts **Font size** in `1 pt` steps (`4.0 / width` speed) and **Zoom** in `10%` (`0.1`) steps (`1.0 / width` speed), mouse wheel scrolling steps **Font size** by `±1 pt` and **Zoom** by `±10%` clamped to valid bounds, `Undo`, `Redo`, and `Save` stay disabled during `draft_dirty`, and opening a modal disables the entire footer

### Requirement: Ctrl+Wheel cursor-anchored zoom on Equation Canvas
Scrolling the mouse wheel while holding `Ctrl` (or the platform command modifier) over the enabled Equation Canvas SHALL adjust Equation Canvas zoom across `150%..=400%` in `10%` increments, synchronize immediately with the footer **Zoom** control, anchor the zoom around the pointer position, and avoid triggering when the Equation Canvas is disabled (`draft_dirty`, modal dialog, or `busy`) or when the pointer is over the inline `\command` popup.

#### Scenario: Ctrl+Wheel over Equation Canvas zooms and synchronizes with footer Zoom
- **WHEN** the Equation Canvas is enabled and the user scrolls up or down with `Ctrl+Wheel` while the pointer is inside the Equation Canvas viewport
- **THEN** Equation Canvas zoom steps by `±10%` (`±0.1`) clamped to `150%..=400%`, the footer **Zoom** control updates immediately to match, the Equation Canvas does not scroll, and the `LaTeX source` box font size remains unchanged

#### Scenario: Equation Canvas Ctrl+Wheel anchors zoom at the pointer location
- **WHEN** an overflowing equation is scrolled inside the Equation Canvas and the user performs `Ctrl+Wheel` over a specific point inside the canvas viewport
- **THEN** the Equation Canvas scroll offsets update in the same frame so the equation point beneath the pointer remains aligned under the pointer (clamped to valid scroll bounds)

#### Scenario: Disabled footer Zoom or active command popup suppresses Equation Canvas Ctrl+Wheel
- **WHEN** `draft_dirty` is true, a modal dialog or `busy` state disables the Equation Canvas or footer, or the pointer is hovering over the open inline `\command` popup while the user performs `Ctrl+Wheel`
- **THEN** Equation Canvas zoom remains unchanged

### Requirement: Consistent selectable target option buttons in editor footer
The editor footer SHALL render the **MathType** and **OMML** output target selector as a borderless `30px`-tall, `6px`-rounded selectable option button group styled identically to the option selectors in **Settings**, spaced `8px` apart horizontally and vertically centered on the footer row alongside **Font size**, **Zoom**, **Undo**, **Redo**, **Save**, and section separators, and SHALL keep **MathType** / **OMML** enabled during `draft_dirty` edits unless disabled by a modal or `busy` state.

#### Scenario: Footer MathType and OMML buttons match Settings selectable button styling and footer alignment
- **WHEN** the editor footer renders in Light mode or Dark mode (enabled, during `draft_dirty`, or disabled by modals)
- **THEN** **MathType** and **OMML** render without circular radio indicators as `30px`-tall, `6px`-rounded borderless buttons (`selected_bg`/`selected_fg` for the active target and `control_bg`/`text_primary` for the inactive target), separated by `8px` horizontal spacing and sharing the vertical centerline of **Font size**, **Zoom**, **Undo**, **Redo**, and **Save**

#### Scenario: Clicking MathType or OMML in the footer switches the active target
- **WHEN** the user clicks the unselected **MathType** or **OMML** button in the footer (including while `draft_dirty` is true without an active modal)
- **THEN** the clicked button adopts the active selected styling, the other target reverts to neutral control styling, the output target updates and persists immediately, and keyboard focus restores to the active editor surface
