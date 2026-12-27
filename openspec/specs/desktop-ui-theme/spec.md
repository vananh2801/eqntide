# desktop-ui-theme Specification

## Purpose

Defines the modern slate visual design system, technical corner-radius and spacing rules, unified hover and tinted-accent selection states, and per-mode Equation canvas color presets for the desktop equation editor.

## Requirements

### Requirement: Ayu Light and Dark theme palette
The desktop application SHALL use layered Zed Editor–inspired Ayu neutral surfaces with readable contrast in Light and Dark modes, a default amber/orange accent on the specified interactive elements, and neutral Batch tree guides and checkbox captions.

#### Scenario: Ayu surfaces and accent assignments remain consistent across controls
- **WHEN** the desktop application styles surfaces, controls, selections, or progress indicators in Light or Dark mode
- **THEN** The desktop application SHALL style both Light and Dark modes using Zed Editor–inspired Ayu neutral surfaces—bright off-white surfaces in Light mode stepping progressively deeper across window backdrop (`app_bg`), panels (`panel_bg`), cards (`card_bg`), and interactive controls (`control_bg`, `control_hover_bg`, `control_active_bg`, as well as tinted `selected_bg` / `selected_hover_bg`) so cards are darker than `app_bg` and both unselected and selected controls sit darker than surrounding surfaces while deepening across idle, hover, and active states, and deep warm charcoal/obsidian surfaces in Dark mode where interactive controls render brighter than surrounding surfaces (`app_bg`, `panel_bg`, `card_bg`) so `app_bg`, `panel_bg`, `card_bg`, and `control_bg` remain visually distinct without surface/control borders—paired with readable foreground contrast and an Ayu signature amber/orange default accent color across selections (including inline `\command` popup suggestions, `ComboBox` selected rows, and footer target option buttons), borderless keyboard-focus highlighting (`selected_bg` / `selected_fg`) on dialog action buttons, text-editing cursors, level-fill opacity controls, checkboxes, hyperlinks, workspace primary actions, and the Batch DOCX progress bar, while keeping Batch folder tree guides derived from `border_hover` and checkbox captions neutral, with Batch row dividers absent.

#### Scenario: Light and Dark modes apply layered neutral surfaces and legible contrast
- **WHEN** the desktop application renders in either Light mode or Dark mode with the default solid theme
- **THEN** window backgrounds (`app_bg`), panels (`panel_bg`), cards (`card_bg`), Equation canvas / LaTeX surfaces (`pal.bg`), and interactive controls (`control_bg`, `selected_bg`) use distinct layered Ayu neutral tones with high-contrast text and icons and the Ayu amber/orange accent without requiring 1px surface or control borders, with Light-mode surfaces stepping darker from `app_bg` -> `panel_bg` -> `card_bg` -> `control_bg` / `selected_bg` (deepening on hover/active) and Dark-mode controls brighter than surrounding dark surfaces (brightening on hover/active)

#### Scenario: Inline canvas command popup aligns leading backslash and highlights selected suggestions with active accent
- **WHEN** the user types `\` on the Equation canvas to open the inline command entry popup and navigates candidate suggestions
- **THEN** the leading `\` prefix is vertically centered with the adjacent command text input, the input box uses a distinct borderless surface fill (`control_bg` or `extreme_bg`), the `\` prefix uses the active theme accent color, and the active suggestion row renders with `selected_bg` and `selected_fg` without an outer popup or selection border

#### Scenario: Batch progress bar and dropdown selections use active accent with crisp contrast
- **WHEN** the Batch DOCX view displays a conversion progress bar (at `0%` or partial progress) or the user opens a `ComboBox` dropdown (`batch-target`, `matrix-fence`)
- **THEN** the progress bar renders borderless with no partial fill stub at `0%` and fills progress with `primary_bg` using split-contrast `primary_fg` text over the filled region and `text_primary` text over the unfilled track, while selected `ComboBox` rows use `selected_bg` and `selected_fg` without a border stroke

#### Scenario: Checkboxes, footer radios, hover borders, and DragValue focus reflect active accent without tinting excluded frames
- **WHEN** interactive controls render across **Editor**, **Batch DOCX**, and **Settings** in enabled, disabled, hovered, or focused states
- **THEN** checked/indeterminate checkboxes outside the Batch tree tint their box indicators with the active accent when enabled and opaque `control_disabled_bg` + `disabled_accent()` when disabled while keeping labels neutral; Batch tree selection SVGs use the active accent when marked and enabled, `disabled_accent()` when marked and disabled, and muted neutral tint when unmarked, preserving transparent SVG backgrounds; selected footer target buttons (`MathType` / `OMML`) use `selected_bg` and `selected_fg`; hovered buttons transition to `control_hover_bg` without a border stroke; focused `DragValue` edits indicate active focus without adding idle borders; and Batch folder tree guides use neutral `border_hover` at reduced intensity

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

### Requirement: Unified hover, active, and disabled interaction feedback
All interactive controls, including primary and secondary buttons, sidebar category buttons, palette items, status bar navigation and footer target option buttons, checkboxes, level-fill controls, and combo boxes, SHALL use unified borderless hover and press fill feedback without expanding widget bounds on hover and SHALL display a pointing-hand cursor on hover when enabled.

#### Scenario: Hovering enabled controls applies consistent surface and cursor feedback
- **WHEN** the user moves the pointer over any enabled button, sidebar item, palette button, status bar navigation or footer target option button, checkbox, level-fill box, or combo box
- **THEN** the control transitions smoothly in background fill tone without painting a border stroke or growing in size and shows a pointing-hand cursor

#### Scenario: Disabled controls suppress interactive hover styling
- **WHEN** a control is disabled during busy states or unparsed LaTeX source drafts
- **THEN** it renders in a muted non-interactive state and does not show active hover emphasis

### Requirement: Fixed Ayu Light and Ayu Dark Equation canvas surfaces
The desktop application SHALL render the Equation canvas and synchronized LaTeX source box as borderless surfaces using the fixed `Ayu light` surface (`#fcfcfc` background with dark ink) in Light mode and the fixed `Ayu dark` surface (`#0d1016` background with light ink over a distinct darker-charcoal `app_bg`) in Dark mode—without multi-preset canvas pickers in Settings—adapting placeholder styling, caret, selection highlight, and scrollbars to maintain contrast and reflect the active accent.

#### Scenario: Default Equation canvas uses a soft light paper surface
- **WHEN** the desktop application renders in Light mode
- **THEN** the Equation canvas and LaTeX source box render borderless on the `Ayu light` (`#fcfcfc`) surface contrasted against the `app_bg` central backdrop with dark ink and high-contrast caret, selection, and placeholder overlays

#### Scenario: Selecting a Dark mode dark canvas preset adapts ink and overlays
- **WHEN** the desktop application renders in Dark mode
- **THEN** the Equation canvas and LaTeX source box render borderless on the `Ayu dark` (`#0d1016`) surface contrasted against a distinct `app_bg` central backdrop with light ink and high-contrast caret, selection highlight, and scrollbars

### Requirement: Uniform button typography and height tiers
The desktop application SHALL use a consistent `30px` standard height for footer controls and Settings opacity controls and a `24px` compact height with non-zero vertical padding for inline actions. Labeled controls SHALL use consistent UI typography.

#### Scenario: Footer controls and Save button align at standard button height
- **WHEN** the editor footer is rendered in either standalone or Office mode
- **THEN** the **MathType**, **OMML**, **Save**, **Font size**, and **Zoom** controls share the `30px` standard control height, and text controls use consistent button font sizing

#### Scenario: Compact inline controls avoid collapsed zero-padding text buttons
- **WHEN** contextual matrix controls (`+ row`, `− row`, `+ col`, `− col`) or status bar action buttons (`Retry`, `Next session`) are displayed
- **THEN** they render at the `24px` compact button height with balanced vertical padding and the same UI text family scale

### Requirement: Consistent typographic scale for math button icons
Font-derived artwork inside palette buttons SHALL use a capped base em size appropriate to its glyph family and template. The artwork SHALL scale down proportionally when it exceeds its available bounds. Sidebar category tiles SHALL use uniform Tabler UI icons.

#### Scenario: Font outlines retain their assigned scale when they fit
- **WHEN** font outlines for palette icons such as Greek letters and named functions are placed in the `40x26` frame
- **THEN** each outline retains its assigned base em size when it fits its available bounds

### Requirement: Bounded vertically scrollable LaTeX source box
The desktop application SHALL render the LaTeX source box inside a fixed-height container (`88px` panel / `80px` input height below the `8px` top gap) with internal vertical scrolling so multi-line LaTeX input never overflows into the Equation canvas or clips beneath the footer, and SHALL display a muted `Type LaTeX here…` placeholder hint rendered in the monospace editor font (`JetBrains Mono NL`) at the synchronized `latex_font_pt` size when the LaTeX buffer is empty.

#### Scenario: Empty LaTeX source box shows muted hint text
- **WHEN** the LaTeX source buffer is empty
- **THEN** the LaTeX source box displays a muted `"Type LaTeX here…"` hint in `FontId::monospace(latex_font_pt)` (scaling on `Ctrl+Wheel`) inside the `80px` input without changing the container height or persisting into exported LaTeX

#### Scenario: Entering multiple newlines keeps LaTeX source bounded and scrollable
- **WHEN** the user presses `Enter` multiple times inside the LaTeX source box so the text exceeds the visible rows
- **THEN** the LaTeX source container keeps its fixed height without overlapping the Equation canvas above or clipping beneath the footer below, and scrolls vertically to keep the active lines accessible

#### Scenario: LaTeX source scrollbar adapts to the active canvas preset
- **WHEN** the user enters multi-line content in the LaTeX source box under any Light or Dark mode canvas preset
- **THEN** the LaTeX source container and its vertical scrollbar use the active canvas preset colors for legible contrast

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

### Requirement: Consistent selectable theme option buttons in Settings
The **Settings** view SHALL present **Light** and **Dark** theme choices as a selectable option button group styled identically to the **Startup focus** selector below it, rather than a single toggle button.

#### Scenario: Switching theme via Light and Dark option buttons
- **WHEN** the user opens **Settings** while Dark mode is active and clicks the **Light** button
- **THEN** the application switches to Light mode, persists the `Light` theme preference, highlights **Light** as selected, and renders **Dark** unselected using the shared selectable button styling

### Requirement: Custom full-window application background image
In **Image** mode with a valid image, the desktop application SHALL cover the full viewport behind every view, preserve the image aspect ratio, apply theme-aware dimming and **Overlay opacity**, and apply **Canvas opacity** independently to the Equation canvas and LaTeX source surfaces.

#### Scenario: Image backgrounds preserve cover scaling and independent surface opacity
- **WHEN** **Image** background mode is active and a valid custom background image is loaded
- **THEN** When **Image** background mode is active and a valid custom background image is loaded, the desktop application SHALL render that image across the full viewport behind all application views (**Editor**, **Batch DOCX**, **Settings**, and **About**) using aspect-preserving cover scaling, layered with a theme-aware dimming scrim (`0%`..`65%`) and translucent-to-opaque chrome/card surfaces controlled by **Overlay opacity** (`38%..=100%`, where `panel_bg`—including the sidebar, top palette panel, footer, and status bar—and `card_bg` use the literal percentage alpha directly and become fully opaque at `100%` while `app_bg` remains transparent over the scrim so the background image stays visible in open areas), while rendering the **Equation canvas** and **LaTeX source** box with the active mode's Ayu `CanvasPalette` whose background surface alpha directly equals **Canvas opacity** across `38%..=100%` (defaulting to `100%` opaque).

#### Scenario: Custom background displays across Editor and secondary views
- **WHEN** the user configures a valid background image in **Image** mode and navigates between the **Editor**, **Batch DOCX**, **Settings**, and **About** views
- **THEN** the background image fills the window behind the application shell with aspect-preserving cover scaling and remains visible across open central backdrop areas, while chrome panels (sidebar, top palette panel, footer, and status bar) and cards use the literal **Overlay opacity** alpha (`38%..=100%`, `255` alpha at `100%`)

#### Scenario: Equation canvas and LaTeX source preserve crisp contrast over a custom background
- **WHEN** a custom background image is active in either Light mode or Dark mode at the default `100%` **Canvas opacity** (or across `38%..=100%`)
- **THEN** the **Equation canvas** and **LaTeX source** box preserve crisp legibility with the active `Ayu light` or `Ayu dark` surface, equation ink, caret, selection, and placeholder colors

#### Scenario: Equation canvas and LaTeX source scale translucency with Canvas opacity over a custom background
- **WHEN** a custom background image is active in either Light mode or Dark mode and **Canvas opacity** is set to `100%`, an intermediate percentage, or `38%`
- **THEN** the **Equation canvas** and **LaTeX source** box share the active `Ayu light` or `Ayu dark` `CanvasPalette` ink, border, caret, selection, and placeholder colors while their background fill (`pal.bg`) alpha equals the literal **Canvas opacity** percentage (`0.38` at `38%` to `1.00` at `100%`, fully opaque by default)

#### Scenario: Clearing or missing background falls back to default slate theme
- **WHEN** **Solid** mode is selected, no background image is configured, the user clicks **Clear**, or the stored background file cannot be loaded
- **THEN** the desktop application renders the opaque Ayu Light or Dark theme surfaces (including opaque `255`-alpha chrome panels and **Equation canvas** / **LaTeX source** fills) and default Ayu accent without visual errors

### Requirement: App background customization controls in Settings
**Settings** SHALL separate **Appearance** and **App background** into full-width cards. The background card SHALL always offer **Solid** / **Image**, reveal image controls only in **Image** mode, and provide the specified thumbnail, image actions, accent matching, and opacity controls without canvas preset pickers.

#### Scenario: Background settings expose mode-specific image and opacity controls
- **WHEN** the user views **Settings** with **Solid** or **Image** background mode selected
- **THEN** The **Settings** view SHALL place **Appearance** (**Light** / **Dark** theme selector) and **App background** in separate full-width cards, where the **App background** card always shows the **Solid** / **Image** selectable mode toggle styled identically to **Light** / **Dark**, hides all image-specific sub-controls whenever **Solid** mode is active, and reveals those image sub-controls only when **Image** mode is selected: a vertically centered row with the `72×48` rounded thumbnail and `Choose image…` / `Clear` buttons (without filename or mode labels beside the thumbnail), a **Match accent color to background** checkbox, a `1%`-stepped **Overlay opacity** level-fill `DragValue` row (`38%..=100%`, `220px` wide × `30px` high), and directly below it a `1%`-stepped **Canvas opacity** level-fill `DragValue` row (`38%..=100%`, `220px` wide × `30px` high, defaulting to `100%`), both level-fill controls displaying their percentage centered inside the `6px`-rounded box (without a slider handle or external right-hand `%` label), painting proportional soft-accent left fills `(value - 38%) / (100% - 38%)`, and supporting horizontal drag and direct numeric entry while ignoring mouse-wheel scroll events so vertical Settings scrolling never conflicts with adjusting opacity, without displaying multi-option Equation canvas preset pickers.

#### Scenario: Multi-row App background layout and vertical canvas preset ordering
- **WHEN** the user views **Settings** with **Image** mode active
- **THEN** **Appearance** (**Light** / **Dark**) and **App background** (**Solid** / **Image**, vertically centered `72×48` thumbnail + `Choose image…` + `Clear`, **Match accent color to background**, `220px` **Overlay opacity** level-fill box, and `220px` **Canvas opacity** level-fill box below **Overlay opacity**) render as separate full-width cards with no filename/mode text next to the thumbnail, no external `%` text to the right of the opacity bars, and no canvas preset picker rows below

#### Scenario: Solid mode hides image customization sub-controls in App background
- **WHEN** the user views **Settings** with **App background** set to **Solid** (with or without a previously imported image stored)
- **THEN** the **App background** card renders only its heading and the **Solid** / **Image** mode buttons, hiding the thumbnail row, `Choose image…`, `Clear`, **Match accent color to background**, **Overlay opacity**, and **Canvas opacity** controls

#### Scenario: Toggling Solid and Image switches background without deleting the saved image
- **WHEN** a custom background image is loaded and the user clicks **Solid** and then clicks **Image**
- **THEN** clicking **Solid** switches immediately to the opaque Ayu solid theme (with opaque Equation canvas and LaTeX source fills) and collapses the image sub-controls while preserving the saved image reference, and clicking **Image** restores the wallpaper, `Canvas opacity` translucency, and the image sub-controls without re-importing

#### Scenario: Selecting an image updates the live background immediately
- **WHEN** the user clicks **Choose image…** in **Settings** (or clicks **Image** when no background image is configured yet) and selects a valid `PNG`, `JPEG`, or `WebP` file
- **THEN** the application displays `Importing background image…` in the bottom status bar without freezing the UI thread, updates the thumbnail preview, switches to **Image** mode, applies the image and derived accent across the window immediately, and displays enabled **Clear**, **Match accent color to background**, **Overlay opacity**, and **Canvas opacity** controls

#### Scenario: Selecting an invalid or unreadable image file preserves previous state and reports status
- **WHEN** the user selects a corrupt or unsupported image file from the file dialog
- **THEN** the application does not crash or discard any previously working background and communicates the failure in the Settings status area or status bar

#### Scenario: Adjusting overlay opacity updates surface translucency in real time
- **WHEN** the user adjusts the **Overlay opacity** level-fill box (`38%..=100%` via horizontal drag or numeric entry) while **Image** mode has an active custom background, or scrolls the mouse wheel while hovering over the bar
- **THEN** adjusting via drag or numeric entry displays the exact percentage (`38%..=100%`) centered inside the `220×30px` bar, `panel_bg` and `card_bg` alphas equal that exact percentage (`0.38` at `38%` to `1.00` / `255` alpha at `100%`), and the theme-tinted `background_scrim` scales from `0%` (at `38%`) to `65%` (at `100%`) without showing scrim percentages on the bar while keeping `app_bg` transparent so open background areas and the thumbnail still show the image underneath, whereas mouse-wheel scrolling over the bar does not alter **Overlay opacity**

#### Scenario: Adjusting canvas opacity updates Equation canvas and LaTeX box translucency in real time
- **WHEN** the user adjusts the **Canvas opacity** level-fill box (`38%..=100%` via horizontal drag or numeric entry) while **Image** mode has an active custom background, or scrolls the mouse wheel while hovering over the bar
- **THEN** adjusting via drag or numeric entry displays the exact percentage (`38%..=100%`) centered inside the `220×30px` bar and the **Equation canvas** and **LaTeX source** box fill alphas equal that exact percentage (`0.38` at `38%` to `1.00` / `255` alpha at `100%`) without changing `panel_bg`, `card_bg`, or the window scrim, whereas mouse-wheel scrolling over the bar does not alter **Canvas opacity**

### Requirement: Transparent dashed placeholders and lightly rounded canvas overlays
Within the Equation canvas, empty structural placeholder boxes (`□`) SHALL render with a dashed border using the active `CanvasPalette` placeholder stroke color, light `2px` corner rounding, and `0` inner fill opacity (`Color32::TRANSPARENT` over the canvas background) without painting an opaque fill patch or leaving baked synthetic square ink visible when the canvas is translucent, and selection highlights SHALL also use `2px` corner rounding.

#### Scenario: Empty structural placeholder displays an unfilled dashed box with light corner rounding
- **WHEN** an empty structural slot (`□`) is rendered on the Equation canvas under any Light or Dark mode `CanvasPreset` or any `Canvas opacity` setting (`38%..=100%`)
- **THEN** the slot displays a dashed outline with `2px` corner rounding, no tinted background fill inside the box (`placeholder_bg` alpha is `0`), and no solid `□` glyph or extra `pal.bg` cover rectangle inside the dashed border, revealing the active opaque or translucent canvas background cleanly

#### Scenario: Placeholder box aligns with the baseline as a cap-height 1:1 square
- **WHEN** an empty placeholder slot renders beside uppercase letters or inside an accent, big operator, evaluation bar, integral, fence, or script (`ABC + \widehat{□}`, `□|_{□}^{□}`, `H|_{B}^{B}`, `\sum_{□}^{□} □`, `\int_{□}^{□} □`, `(□)`, `x^{y^{□}}`) across supported Zoom (`150%..=400%`) and display-scale values
- **THEN** the outer dashed outline spans a `1:1` square matching uppercase cap height (`0.66 em × 0.66 em` in Display/Text, `0.71 em × 0.71 em` in Script, `0.74 em × 0.74 em` in ScriptScript) sitting flush on the active row baseline (`descent = 0`) without shrinking below uppercase letters or dropping below the baseline, scales its corner radius (`<= 2px`), stroke width, and corner-symmetric dash cadence proportionally with box size, clears adjacent fence tips via its `0.04 em` horizontal sidebearings, and keeps its centered 76%-height caret strictly inside the square

### Requirement: Adaptive Light and Dark accent derivation from imported background images
When a background image is imported, the desktop application SHALL extract a dominant chromatic accent seed from the image and derive separate Light-mode (deeper) and Dark-mode (brighter) accent tokens with accessible contrast across UI controls, popup chrome, and canvas highlights whenever **Image** mode and **Match accent color to background** are active.

#### Scenario: Imported background yields distinct Light and Dark mode accent tones
- **WHEN** a colorful background image is active with **Match accent color to background** enabled
- **THEN** Light mode applies a deeper accent tone for legible text and primary/selected surfaces, while Dark mode applies a brighter accent tone from the same hue, propagating across opacity level-fill bars, checkboxes, footer target selection buttons, Batch progress bar, `ComboBox` and inline `\command` popup selections (`\` prefix + active suggestion row), and canvas highlights while preserving readable foreground contrast

#### Scenario: Disabling adaptive accent or switching to Solid restores default Ayu accent
- **WHEN** the user unchecks **Match accent color to background** or switches **App background** to **Solid**
- **THEN** UI controls, global widget styles, opacity level-fill bars, checkboxes, footer target selection buttons, Batch progress bar, `ComboBox` and inline `\command` popup chrome, and canvas accent highlights immediately revert to the default Ayu amber/orange accent while preserving the stored accent seed for when adaptive **Image** mode is re-enabled

### Requirement: Modal workspace dimming and visible keyboard focus rings
When a desktop modal dialog or blocking operation disables the workspace, the **Equation canvas** SHALL dim uniformly alongside surrounding panels—preserving full `1.0` opacity only during unparsed `draft_dirty` LaTeX typing—while dialog action buttons SHALL highlight keyboard focus with borderless `selected_bg` / `selected_fg` fills and non-dialog workspace buttons SHALL retain their `1.0px` contrast focus borders.

#### Scenario: Equation canvas dims alongside surrounding panels behind modals
- **WHEN** **Finish current equation** or **Custom matrix** is open over the editor view
- **THEN** the **Equation canvas** does not override outer disabled dimming to `1.0` opacity and appears dimmed consistently with the palette, LaTeX source box, sidebar, and footer

#### Scenario: Equation canvas remains full opacity during draft_dirty LaTeX typing
- **WHEN** no modal or `busy` operation is active and the user enters an incomplete LaTeX draft (`draft_dirty == true`)
- **THEN** the **Equation canvas** keeps `1.0` opacity so the last valid equation preview remains crisp and legible

#### Scenario: Keyboard-focused primary and standard buttons show a distinct 1px focus border
- **WHEN** a non-dialog workspace primary button (`Save`, `Convert`) or standard button holds keyboard focus
- **THEN** it renders a clearly visible `1.0px` contrast focus stroke (`tokens.text_primary` in Dark mode / `tokens.primary_fg` in Light mode on primary buttons; `tokens.accent` on standard buttons) distinct from its background fill in both Light and Dark modes without increasing button height or border thickness relative to neighboring buttons

#### Scenario: Keyboard-focused dialog action buttons show borderless accent-tinted highlight without focus borders
- **WHEN** a dialog action button holds keyboard focus in Light mode or Dark mode
- **THEN** it renders borderless (`Stroke::NONE`) with `selected_bg` fill and `selected_fg` text (shifting to `selected_hover_bg` when hovered or pressed), while unfocused dialog action buttons render borderless with `control_bg` (or `control_hover_bg` on hover) and `text_primary`

### Requirement: Borderless chrome with preserved region dividers, tree lines, and indicator strokes
The desktop application SHALL omit card, canvas, LaTeX box, modal, popup, thumbnail, progress-bar, status-bar outer box, and idle/hovered/selected control borders, relying on layered Ayu neutral fills while preserving structural region dividers, Batch DOCX tree lines, Equation canvas dashed placeholders, functional widget indicators, and the temporary Batch DOCX drop-target outline.

#### Scenario: Editor and secondary tabs render region divider lines without card, canvas, or button borders
- **WHEN** the user views the **Editor**, **Batch DOCX**, **Settings**, or **About** tab in either Light mode or Dark mode (Solid or Image background)
- **THEN** the sidebar vertical divider, top palette panel bottom horizontal divider, footer horizontal divider, status-bar top horizontal divider, and section separators render cleanly over panel fills while no status-bar outer box, card border, Equation canvas / LaTeX box outer border, progress bar outer border, or idle/hovered/selected button/dropdown border is drawn, except for the temporary Batch DOCX drop-target outline during an eligible external drag; distinct layered surface and control fills keep every region and control clearly legible

#### Scenario: Batch DOCX folder tree preserves internal hierarchy and row lines
- **WHEN** the user views queued items in **Batch DOCX** in its sole folder-tree presentation
- **THEN** the outer list card renders without a border while the internal horizontal row dividers and vertical/horizontal folder hierarchy connector lines continue to render normally

#### Scenario: Hovering and selecting controls transitions fill colors without borders
- **WHEN** the user hovers over enabled controls or selects sidebar categories, status bar view buttons, footer target buttons, Settings toggles, or `ComboBox` rows
- **THEN** background and foreground tones update cleanly without painting hover or selection border strokes

#### Scenario: Checkbox, radio, slider, placeholder, and bridge indicators stay visible
- **WHEN** checkboxes, empty canvas placeholders (`□`), or the disconnected status-bar bridge icon render
- **THEN** checkbox squares, dashed canvas placeholder outlines, and the hollow disconnected bridge circle remain clearly visible

### Requirement: Footer Font size and Zoom level-fill controls with wheel adjustment
The editor footer SHALL place labeled **Zoom** and **Font size** level-fill boxes side by side, support drag, numeric entry, and hover-wheel adjustment, and disable them during modal or busy states while keeping them enabled during dirty LaTeX typing.

#### Scenario: Footer numeric controls preserve sizing, ranges, steps, and disabled gating
- **WHEN** the editor footer renders or handles input while idle, busy, displaying a modal, or accepting dirty LaTeX input
- **THEN** the editor footer renders **Zoom** (`150%..=400%` in `10%` steps, without a Reset button) beside **Font size** (`6.0..=72.0 pt` in `1 pt` steps) with external labels, `30px` height, and `6px` corner radius
- **AND** both controls are disabled during modal or busy states and remain enabled during dirty LaTeX typing, while **Save** is disabled during dirty LaTeX typing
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
- **AND** **Save** stays disabled during dirty LaTeX typing, and opening a modal disables the entire footer

### Requirement: Fixed desktop scrollbars for overflowing content
Except for the editor palette, desktop scroll areas SHALL use the unified Equation canvas scrollbar style, reserve space outside overflowing viewports, and isolate persisted scroll state per area. Fitting axes SHALL immediately hide their scrollbar and reclaim its space; the palette SHALL remain scrollbar-free at a constant three-row height.

#### Scenario: Scroll areas preserve handle styling and isolate state across views
- **WHEN** a desktop scroll area renders an overflowing or fitting axis, or navigation switches between views
- **THEN** Desktop scroll areas except the editor palette SHALL use the unified **Equation canvas** scrollbar style (`6px` fixed thickness, `10px` inner content gap, `extreme_bg` track, muted `scroll_inactive` idle handle, `scroll_hover` color (softened darker from `accent` in Dark mode, lighter in Light mode) on pointer hover, and keeps that `scroll_hover` tone (`scroll_active` = `scroll_hover`) while dragging) for each overflowing axis, occupying dedicated space outside the viewport without changing inner widget text/icon colors. Each scroll area across views SHALL isolate its persisted scroll state (`id_salt`) so navigating between overflowing tabs and fitting tabs (such as **Settings** -> **Back** -> **About**) never flashes or animates a stale scrollbar when the active tab fits. When an axis fits, its scrollbar SHALL be hidden and its space returned to the viewport. The editor palette SHALL omit scrollbars and reserve a constant height for three rows.

#### Scenario: Overflowing content shows a scrollbar while the pointer is elsewhere
- **WHEN** scrollable content outside the editor's palette (**Settings**, **About**, **Batch DOCX**, **Palette Shortcuts**, **LaTeX source**, **Equation canvas**, or inline `\command` suggestions) overflows and the pointer is outside the scroll area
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

#### Scenario: Equation canvas shows scrollbars on the axes with overflow
- **WHEN** the equation exceeds the available viewport on one or both supported axes
- **THEN** each axis that needs scrolling has its own visible `6px` scrollbar beside or below the viewport, outside the equation content

#### Scenario: Horizontal palette scrollbar leaves all tile rows accessible
- **WHEN** the active palette category exceeds the available width in its three-row layout
- **THEN** the palette displays no scrollbar, all three rows remain fully visible vertically, and the palette occupies the same height as a category that fits

### Requirement: Ctrl+Wheel cursor-anchored zoom on Equation canvas
Scrolling the mouse wheel while holding `Ctrl` (or the platform command modifier) over the enabled Equation canvas SHALL adjust Equation canvas zoom across `150%..=400%` in `10%` increments, synchronize immediately with the footer **Zoom** control, anchor the zoom around the pointer position, and avoid triggering when the Equation canvas is disabled (`draft_dirty`, modal dialog, or `busy`) or when the pointer is over the inline `\command` popup.

#### Scenario: Ctrl+Wheel over Equation canvas zooms and synchronizes with footer Zoom
- **WHEN** the Equation canvas is enabled and the user scrolls up or down with `Ctrl+Wheel` while the pointer is inside the Equation canvas viewport
- **THEN** Equation canvas zoom steps by `±10%` (`±0.1`) clamped to `150%..=400%`, the footer **Zoom** control updates immediately to match, the Equation canvas does not scroll, and the `LaTeX source` box font size remains unchanged

#### Scenario: Equation canvas Ctrl+Wheel anchors zoom at the pointer location
- **WHEN** an overflowing equation is scrolled inside the Equation canvas and the user performs `Ctrl+Wheel` over a specific point inside the canvas viewport
- **THEN** the Equation canvas scroll offsets update in the same frame so the equation point beneath the pointer remains aligned under the pointer (clamped to valid scroll bounds)

#### Scenario: Disabled footer Zoom or active command popup suppresses Equation canvas Ctrl+Wheel
- **WHEN** `draft_dirty` is true, a modal dialog or `busy` state disables the Equation canvas or footer, or the pointer is hovering over the open inline `\command` popup while the user performs `Ctrl+Wheel`
- **THEN** Equation canvas zoom remains unchanged

### Requirement: Ctrl+Wheel font-size zoom on LaTeX source box
Scrolling the mouse wheel while holding `Ctrl` (or the platform command modifier) over the enabled `LaTeX source` box SHALL adjust only the `LaTeX source` monospace font size across `8.0..=32.0 pt` in `0.5 pt` increments (default `13.0 pt`) without changing Equation canvas zoom, equation export font size, footer **Font size** / **Zoom** controls, or the fixed `88px` / `80px` panel height.

#### Scenario: Ctrl+Wheel over LaTeX source scales monospace text independently
- **WHEN** the user scrolls up or down with `Ctrl+Wheel` while the pointer is inside the `LaTeX source` box (including during an active `draft_dirty` edit)
- **THEN** the `LaTeX source` monospace font size steps by `±0.5 pt` clamped to `8.0..=32.0 pt` without vertically scrolling the box, without resizing the `88px` / `80px` container, and without altering Equation canvas zoom or footer **Font size** / **Zoom** values

#### Scenario: Footer Zoom and Font size controls do not affect LaTeX source font size
- **WHEN** the user adjusts the footer **Zoom** or **Font size** control via drag, text entry, or wheel
- **THEN** the `LaTeX source` box retains its configured monospace font size

### Requirement: Consistent selectable target option buttons in editor footer
The editor footer SHALL render the **MathType** and **OMML** output target selector as a borderless `30px`-tall, `6px`-rounded selectable option button group styled identically to the option selectors in **Settings**, spaced `8px` apart horizontally and vertically centered on the footer row alongside **Font size**, **Zoom**, **Save**, and section separators, and SHALL keep **MathType** / **OMML** enabled during `draft_dirty` edits unless disabled by a modal or `busy` state.

#### Scenario: Footer MathType and OMML buttons match Settings selectable button styling and footer alignment
- **WHEN** the editor footer renders in Light mode or Dark mode (enabled, during `draft_dirty`, or disabled by modals)
- **THEN** **MathType** and **OMML** render without circular radio indicators as `30px`-tall, `6px`-rounded borderless buttons (`selected_bg`/`selected_fg` for the active target and `control_bg`/`text_primary` for the inactive target), separated by `8px` horizontal spacing and sharing the vertical centerline of **Font size**, **Zoom**, and **Save**

#### Scenario: Clicking MathType or OMML in the footer switches the active target
- **WHEN** the user clicks the unselected **MathType** or **OMML** button in the footer (including while `draft_dirty` is true without an active modal)
- **THEN** the clicked button adopts the active selected styling, the other target reverts to neutral control styling, the output target updates and persists immediately, and keyboard focus restores to the active editor surface

### Requirement: Prompt hover tooltips for icon-only controls
The desktop application SHALL show hover tooltips for icon-only controls after a `0.2s` delay.

#### Scenario: Hovering over an icon-only control reveals its tooltip quickly
- **WHEN** the user hovers over an icon-only palette item or footer button with a tooltip
- **THEN** its tooltip appears after a `0.2s` delay

### Requirement: Sidebar category selection with contrasting text and icons
The selected sidebar category button SHALL highlight using a borderless tinted accent background paired with contrasting accent foreground text and Tabler icons in both Light and Dark modes.

#### Scenario: Selected sidebar category keeps icon and label contrast in Light and Dark modes
- **WHEN** a sidebar category button is selected in either Light mode or Dark mode
- **THEN** the button displays a borderless tinted accent background and its label and Tabler icons use the matching high-contrast foreground accent color

#### Scenario: Idle unselected sidebar buttons blend into the panel
- **WHEN** a category button is unselected and the pointer is outside it
- **THEN** its background is transparent
- **AND** hovering the enabled button displays the standard hover fill without changing its size or padding

### Requirement: Minimum window and Equation canvas layout
The desktop application SHALL launch at its supported minimum inner size. That size SHALL fit the full sidebar, padded three-row palette, fixed-height LaTeX source, and complete single-row editor footer in standalone and Office mode. The Equation canvas SHALL use the remaining space with uniform `8px` vertical gaps to the palette and LaTeX source, and the LaTeX source SHALL have a matching gap to the footer.

#### Scenario: Default launch opens with balanced canvas height
- **WHEN** the desktop application opens with its default viewport configuration
- **THEN** its inner size matches the supported minimum of `1058 x 570` logical pixels, the top palette panel reserves `8px` top and bottom padding around its three-row tile grid, and the LaTeX source panel reserves its fixed `88px` height (`80px` input below an `8px` top gap)
- **AND** the Equation canvas fills the remaining central area with uniform `8px` vertical spacing below the palette divider, above the LaTeX source box, and below the LaTeX source box to the footer divider

#### Scenario: The complete editor footer fits at the minimum size
- **WHEN** the editor is displayed at the supported minimum window size in a standalone or Office session across shipped languages
- **THEN** the target options, numeric controls, pin button, and right-aligned standalone split Save button (`Save PNG` / `Save EMF` / `Save MathML` + format chevron) or Office **Save & Return to Document** button fit on one row without clipping or overlapping

### Requirement: Editor footer without Undo and Redo buttons
The editor footer SHALL omit Undo and Redo buttons and any spacing or section separator used exclusively by that button group. The remaining controls SHALL retain their existing behavior and alignment.

#### Scenario: Footer omits history buttons in standalone and Office modes
- **WHEN** the editor footer renders in standalone or Office mode under either Light or Dark theme
- **THEN** no Undo or Redo button is displayed
- **AND** output target, Font size, Zoom, and Save controls remain on the footer row without an empty history-button group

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

### Requirement: DPI-aware SVG artwork for internal desktop icons
The desktop application SHALL derive internal UI icon and About logo pixels from bundled SVG artwork at the current physical display size, preserving logical dimensions, assigned artwork, theme tinting, sidebar stroke weight, accessibility labels, and interaction behavior across supported rendering backends.

#### Scenario: Internal icons render at integer and fractional display scales
- **WHEN** the application displays sidebar, status bar, secondary-view icons, or the About logo at 100%, 125%, 150%, 200%, or 300% display scale
- **THEN** artwork is rasterized from SVG at the corresponding physical dimensions instead of scaling a fixed-resolution PNG
- **AND** status icons remain 16 DIP, sidebar category icons remain 20 DIP, and the About logo remains 80 DIP with their existing layout and hitboxes
- **AND** the logo retains its authored colors while monochrome icons retain theme-aware foreground tinting

#### Scenario: Fractional scales preserve one-to-one cached pixels
- **WHEN** internal icons render at fractional display scales such as 120%, 125%, or 175%
- **THEN** their painted origins align to physical pixels and painted extents equal the cached raster dimensions
- **AND** logical widget allocation, action names, and selection accessibility remain unchanged

#### Scenario: Moving between displays replaces obsolete icon resolutions
- **WHEN** the effective display scale changes while the application is open
- **THEN** displayed icon textures match the new physical sizes and obsolete resolution variants are released after the frame transition
- **AND** changing Equation canvas zoom alone does not alter UI icon resolution

#### Scenario: Hardware and software backends display the same SVG artwork
- **WHEN** the same view is rendered through the software, wgpu, or glow backend at the same display scale
- **THEN** all internal icons remain visible with equivalent artwork, tint, alignment, and clipping
- **AND** no GPU-specific SVG rendering capability is required

### Requirement: Reusable and bounded internal icon rendering resources
The desktop application SHALL reuse rasterized icon resources for unchanged artwork and physical dimensions, share monochrome resources across color states, and bound retained resources so repeated navigation and scale changes do not accumulate obsolete variants.

#### Scenario: Normal interaction reuses existing rasterized icons
- **WHEN** an already displayed icon is redrawn, hovered, selected, disabled, or recolored by a theme or adaptive-accent change without a physical-size change
- **THEN** its SVG is not rasterized again and no replacement texture pixel upload is requested solely for the color change

#### Scenario: Repeated scale changes reach a stable resource bound
- **WHEN** navigation and display-scale changes are repeated and all pending frame updates have completed
- **THEN** retained icon resources remain within the documented cache limits and obsolete scale variants do not accumulate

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

### Requirement: Subtle Batch tree connectors without row dividers
The populated Batch DOCX queue SHALL omit horizontal row dividers and retain continuous, neutral tree connectors approximately 1 logical pixel thick. Connectors SHALL be visually quieter than row icons and labels and remain visible without hover in Light and Dark modes.

#### Scenario: Deep hierarchy retains readable branches
- **WHEN** the queue displays several expanded folder levels and sibling files
- **THEN** faint vertical guides and short horizontal branches show parent/child relationships without crossing row controls
- **AND** the final sibling branch terminates at its row center and no row-wide divider is drawn

#### Scenario: Scrolled tree preserves connector continuity
- **WHEN** part of an expanded tree scrolls outside the queue viewport
- **THEN** visible ancestor guides remain continuous across rows and stop at the correct final descendant

### Requirement: Borderless Batch tree disclosure chevrons
Batch folder rows SHALL use a right-pointing chevron when collapsed and a down-pointing chevron when expanded, replacing plus/minus controls. Each disclosure control SHALL have a 24px square interaction area, transparent idle fill, neutral hover fill, visible keyboard focus, and an accessible expand/collapse name.

#### Scenario: Pointer and keyboard expand folders independently of selection
- **WHEN** a user activates a folder chevron by pointer or keyboard
- **THEN** its expansion state and chevron direction change without altering descendant selections or retained results
- **AND** expansion remains available during conversion while checkbox editing remains disabled

#### Scenario: Pointer activation does not leave a persistent focus highlight
- **WHEN** a user clicks a disclosure chevron and then moves the pointer outside its interaction area
- **THEN** its control background and focus outline disappear without requiring list scrolling
- **AND** keyboard navigation can still focus and activate the chevron with visible focus feedback

### Requirement: Simple stateful icons and aligned Batch tree columns
Batch queue rows SHALL use neutral 16px Tabler outline icons: `folder` for collapsed groups, `folder-open` for expanded groups, and `file` for documents. At equal depth, folder and file rows SHALL align checkbox, icon, and name columns, reserving an empty disclosure slot for files and using a consistent 24px depth increment.

#### Scenario: Mixed siblings share columns
- **WHEN** a folder contains both documents and subfolders
- **THEN** their checkboxes, icons, and names align at the same depth
- **AND** document icons contain no DOCX lettering and checked indicators retain the active accent color

#### Scenario: Standalone inputs follow the same visual structure
- **WHEN** standalone documents appear under Individual files
- **THEN** they use the same file icon and column alignment as folder-derived documents

### Requirement: Neutral Batch row hover feedback
Batch queue rows SHALL show a subtle neutral background while hovered, without changing row dimensions, text positions, selection state, or expansion state. Row hover SHALL remain distinct from checkbox selection and individual control hover or focus feedback.

#### Scenario: Hover feedback across themes and backgrounds
- **WHEN** the pointer moves between queue rows in Light or Dark mode with Solid or Image backgrounds and default or adaptive accent
- **THEN** the hovered row receives a bounded neutral background while connectors, icons, names, and statuses remain legible
- **AND** hovering or clicking otherwise noninteractive row space does not toggle selection or expansion

### Requirement: Uniform Batch icon grid
Batch queue rows SHALL center 16px chevron, checkbox, and folder/file artwork in consecutive 24px square slots. The center spacing SHALL equal the 24px tree depth increment so child disclosure icons align with parent checkboxes and child checkboxes align with parent folder icons. Document rows SHALL reserve the same disclosure slot.

#### Scenario: All leading icons follow one grid
- **WHEN** expanded and collapsed folders, selected and unselected documents, and partial-selection groups appear at multiple depths
- **THEN** the three leading icon slots have equal center spacing and shared vertical centers
- **AND** matching columns align across rows in Light and Dark modes at 100% and 125% scale

### Requirement: SVG Batch selection indicators
Batch checkboxes SHALL render the supplied Tabler `square` and `square-check` icons for unselected and selected states, and `square-minus` for partial groups. Selection indicators SHALL retain active-accent tinting, checkbox accessibility, keyboard activation, disabled editing during conversion, and the same 24px target in every state.

#### Scenario: Checkbox artwork changes without shifting columns
- **WHEN** a user changes document or folder selection by pointer or keyboard
- **THEN** the appropriate SVG or partial-selection indicator appears without moving neighboring icons or names
- **AND** group actions include collapsed descendants and preserve recorded outcomes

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

### Requirement: Titled Adwaita client-side decorations on GNOME Wayland
On Linux Wayland compositors that do not provide server-side window decorations (such as GNOME Mutter), the desktop application SHALL render titled Adwaita client-side decorations via `winit`'s `wayland-csd-adwaita-crossfont` backend without introducing unmaintained `ab_glyph` or `ttf-parser` crates, while preserving native server-side decorations on KDE Plasma and Windows.

#### Scenario: GNOME Wayland renders titled Adwaita window frame instead of FallbackFrame
- **WHEN** `eqntide-desktop` runs on a Linux Wayland session whose compositor declines `xdg-decoration` (such as Ubuntu GNOME)
- **THEN** the window frame renders Adwaita client-side decorations displaying the window title (`EqnTide — Equation Editor`) and standard Adwaita controls rather than `winit`'s untitled fallback bar

#### Scenario: Wayland CSD dependency choice preserves workspace dependency policy
- **WHEN** `cargo deny --all-features --workspace --locked check advisories licenses bans sources` and `python3 scripts/checks/check_workspace.py` run after enabling `wayland-csd-adwaita-crossfont`
- **THEN** both checks pass with zero errors and neither `ab_glyph` nor `ttf-parser` appears in the workspace dependency graph

### Requirement: Native window frame theme synchronizes with appearance preference
The desktop application SHALL synchronize the persisted `ThemeMode` (`System`, `Light`, or `Dark`) to the native window frame theme on startup and whenever the user switches **Light** or **Dark** in **Settings**, without emitting redundant theme updates during idle rendering.

#### Scenario: Switching Light and Dark in Settings updates native window frame theme
- **WHEN** the user switches **Appearance** in **Settings** between **Light** and **Dark** (or launches with a saved Light/Dark preference)
- **THEN** the desktop application updates both the `egui` theme and the native window frame theme (`SystemDefault`, `Light`, or `Dark`) so Wayland Adwaita CSD and Windows title bars match the selected mode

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

### Requirement: Uniform secondary-view Back spacing and outer margins
Secondary desktop views (**Batch DOCX**, **Settings**, and **About**) SHALL use uniform `12px` outer margins on all four sides (top, bottom, left, and right) and a uniform `12px` vertical gap between the shared **Back** button and the first content surface below it, while keeping the **Editor** tab's existing `8px` vertical panel padding unchanged.

#### Scenario: Back button and top content align across all secondary tabs
- **WHEN** the user switches between **Batch DOCX**, **Settings**, and **About** at the supported minimum window size or larger
- **THEN** the **Back** button shares identical top and left offsets (`12px` from the content area edges) across all three tabs
- **AND** the first card or workspace surface below **Back** starts at the same vertical offset (`12px` below **Back**) across all three tabs without doubled parent/child spacing

#### Scenario: Secondary-view bottom margins match horizontal margins without affecting Editor
- **WHEN** **Batch DOCX**, **Settings**, **About**, and **Editor** render in Light or Dark mode
- **THEN** **Settings** and **About** reserve `12px` below their scrollable content area above the status bar, matching **Batch DOCX**'s `12px` margin above the batch footer and all three tabs' `12px` left/right margins
- **AND** the **Editor** tab retains its `8px` vertical padding between the palette ribbon, Equation canvas, and footer

### Requirement: Flush rounded-corner clipping for level-fill controls
All desktop level-fill numeric controls (**Font size** and **Zoom** in the editor footer, and **Overlay opacity** and **Canvas opacity** in **Settings**) SHALL paint their proportional soft-accent left fill so its outer boundary stays strictly flush with the `6px`-rounded neutral track silhouette at every value in the control's range, without protruding outside either the left or right rounded corners when the fill is narrow or nearly full.

#### Scenario: Narrow left fills preserve the track's 6px left corner curvature
- **WHEN** a level-fill control renders a non-minimum value whose proportional fill width is narrower than twice the `6px` corner radius (including widths narrower than `6px`, such as **Font size** `7–11 pt`, **Zoom** `160%`, or **Overlay opacity** `39%`, and widths between `6px` and `12px`, such as **Font size** `12–16 pt` or **Zoom** `170%–180%`)
- **THEN** the rendered fill matches the track's full `6px` top-left and bottom-left corner curvature, terminates vertically at the proportional fill width without clamping to a minimum bar width, and never protrudes outside the track's rounded corners

#### Scenario: Near-full fills remain clipped inside the track's 6px right corners
- **WHEN** a level-fill control renders a value whose unfilled remainder is narrower than the `6px` corner radius (such as **Font size** `67–71 pt`, **Zoom** `390%`, or **Overlay opacity** `99%`)
- **THEN** the rendered fill follows the track's `6px` top-right and bottom-right corner curves up to its proportional horizontal cutoff and never protrudes outside the track's right rounded corners

#### Scenario: Minimum and maximum boundary values match the track cleanly
- **WHEN** a level-fill control renders at its minimum value (**Font size** `6 pt`, **Zoom** `150%`, **Overlay/Canvas opacity** `38%`) or maximum value (**Font size** `72 pt`, **Zoom** `400%`, **Overlay/Canvas opacity** `100%`)
- **THEN** the minimum value paints only the neutral `6px`-rounded track with no accent fill sliver, and the maximum value fills the entire `6px`-rounded track flush on all four corners

### Requirement: Wheel isolation in desktop dropdowns
While the pointer is over an open desktop dropdown, wheel input SHALL affect only its list. Wheel input alone SHALL leave the selection unchanged. Blocked motion SHALL settle without continued immediate redraws and allow the first inward wheel step to move an overflowing list.

#### Scenario: A dropdown scrolls over a scrollable parent
- **WHEN** the user scrolls the Keyboard Shortcuts category menu with options above or below the visible portion
- **THEN** only the popup list moves and all options remain reachable
- **AND** the Settings page, the shortcuts table and the committed filter stay unchanged

#### Scenario: Continuous wheel input at a limit
- **WHEN** the user repeatedly wheels outward at either edge of a dropdown, over a list that fits (including the Save format menu), or over popup chrome, borders, or its scrollbar
- **THEN** the underlying view stays fixed and the menu remains open
- **AND** after any finite feedback there are no immediate updates driven solely by the blocked motion between events or after the last event

#### Scenario: Reversal after a blocked wheel
- **WHEN** the user reverses wheel direction at a boundary of an overflowing dropdown
- **THEN** the first inward step moves the list without waiting for earlier outward motion to decay

#### Scenario: Dismissal during motion
- **WHEN** a scrolling dropdown closes via Escape, an outside click, keyboard selection (`Enter`/`Space`), or programmatic dismissal and the user then scrolls a different control
- **THEN** residual menu motion never moves the underlying view or commits an unintended choice
- **AND** the new control receives the fresh input with its usual modifier behavior
