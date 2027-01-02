# desktop-shell-and-theme Specification

## Purpose

Defines desktop UI theming, keyboard zone navigation, modal dialogs, status bar, localization, window activation, and software renderer policies.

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
- **WHEN** the desktop application renders the **Editor**, **TikZ**, **Batch DOCX**, **Settings**, **About**, or any centered modal or standalone dialog in Light or Dark mode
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
- **THEN** the desktop application renders that image across the full viewport behind all application views (**Editor**, **TikZ**, **Batch DOCX**, **Settings**, and **About**) using aspect-preserving cover scaling, layered with a theme-aware dimming scrim (`0%`..`65%`) and translucent-to-opaque chrome/card surfaces controlled by **Overlay opacity** (`38%..=100%`, where `panel_bg`—including the sidebar, top palette panel, footer, and status bar—and `card_bg` use the literal percentage alpha directly and become fully opaque at `100%` while `app_bg` remains transparent over the scrim so the background image stays visible in open areas), while rendering the **Equation canvas** and **LaTeX source** box with the active mode's Ayu `CanvasPalette` whose background surface alpha directly equals **Canvas opacity** across `38%..=100%` (defaulting to `100%` opaque).

#### Scenario: Custom background displays across Editor and secondary views
- **WHEN** the user configures a valid background image in **Image** mode and navigates between the **Editor**, **TikZ**, **Batch DOCX**, **Settings**, and **About** views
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
- **WHEN** the user views the **Editor**, **TikZ**, **Batch DOCX**, **Settings**, or **About** tab in either Light mode or Dark mode (Solid or Image background)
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
- **WHEN** the user navigates between the editor, **TikZ**, **Batch DOCX**, **Settings**, and **About** views
- **THEN** the status bar navigation buttons display `geometry`, `file-type-docx`, `settings`, and `info-circle`, and the **Back** buttons display `chevron-left` in both themes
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

### Requirement: Numbered workspace zones across all five desktop tabs
Each desktop tab SHALL expose ordered numbered major UI zones (`1..N`): Editor (Sidebar, Palette, Equation Canvas, LaTeX Source, Footer, Status bar), TikZ (Left header action bar, optional Code/Template/CWL list body below it, Preview pane, Footer, Status bar), Batch (Toolbar, optional File Queue when non-empty, Footer, Status bar), Settings (Settings Content, Status bar), and About (About Content, Status bar).

#### Scenario: Editor exposes six numbered zones
- **WHEN** the user is on the Editor tab and activates the `Alt` zone overlay
- **THEN** numbered badges `1` through `6` are shown for Sidebar, Palette, Equation Canvas, LaTeX Source, Footer, and Status bar in order

#### Scenario: TikZ splits the left header bar and lower body into separate zones
- **WHEN** the user is on the TikZ tab in code, inline template, or populated CWL manager mode and activates the `Alt` zone overlay
- **THEN** five zones are numbered: `(1)` Left header action bar, `(2)` Code/Template editor or CWL file list, `(3)` Preview pane, `(4)` Footer, and `(5)` Status bar
- **AND** when the inline CWL list is empty, the lower body zone is omitted so only `(1)` Left header, `(2)` Preview pane, `(3)` Footer, and `(4)` Status bar are numbered

#### Scenario: Batch omits the File Queue zone when no files are queued
- **WHEN** the user is on the Batch tab with an empty file queue and activates the `Alt` zone overlay
- **THEN** only three zones are numbered: `(1)` Toolbar, `(2)` Footer, and `(3)` Status bar, and once a file is added, File Queue becomes `(2)` with Footer as `(3)` and Status bar as `(4)`

#### Scenario: Settings combines all cards into one navigable content zone
- **WHEN** the user is on the Settings tab and activates the `Alt` zone overlay
- **THEN** two zones are numbered: `(1)` Settings Content and `(2)` Status bar

### Requirement: Standalone Alt-tap toggles the numbered zone overlay with red active highlight
Pressing and releasing `Alt` alone without another key press, pointer click, or window focus loss SHALL toggle the numbered zone overlay on the active workspace tab. While open, the badge of the currently selected zone (defaulting to the zone currently holding focus) SHALL render with a high-contrast red highlight.

#### Scenario: Tapping Alt opens the overlay with the active zone highlighted in red
- **WHEN** focus is on Equation Canvas (zone `3`) and the user presses and releases `Alt` alone
- **THEN** the numbered zone overlay appears with badge `3` highlighted in red and all other zone badges in neutral high-contrast styling

#### Scenario: Alt chord shortcuts and Alt+Tab do not open the overlay
- **WHEN** the user presses `Alt+F`, `Ctrl+Alt+V`, or `Alt+Tab` (causing window focus loss) and then releases `Alt`
- **THEN** the zone overlay does not open and any assigned `Alt` shortcut executes normally

#### Scenario: Number keys jump directly and dismiss the overlay
- **WHEN** the zone overlay is open on Editor and the user presses `2` (top-row or numpad)
- **THEN** keyboard focus moves immediately to the Palette zone and the overlay closes

#### Scenario: Tab and Shift+Tab move the red highlight and Enter confirms
- **WHEN** the zone overlay is open with badge `3` highlighted in red and the user presses `Tab`, then `Shift+Tab`, then `Tab`, then `Enter`
- **THEN** the red highlight moves `3 -> 4 -> 3 -> 4` without moving underlying focus until `Enter` is pressed, and pressing `Enter` moves focus to zone `4` (LaTeX Source) and closes the overlay

#### Scenario: Esc, a second Alt tap, or a pointer click cancels the overlay
- **WHEN** the zone overlay is open and the user presses `Esc`, taps `Alt` again, or clicks anywhere with the pointer
- **THEN** the overlay closes immediately and focus remains where it was before opening the overlay (or moves to the clicked target on click)

### Requirement: Instant adjacent zone switching with Ctrl+Tab and Ctrl+Shift+Tab
When no modal, shortcut recorder, or blocking popup is active, pressing `Ctrl+Tab` SHALL move keyboard focus immediately to the next numbered zone (with wraparound) and pressing `Ctrl+Shift+Tab` SHALL move keyboard focus immediately to the previous numbered zone (with wraparound) without opening the `Alt` overlay.

#### Scenario: Returning from Equation Canvas to Palette with Ctrl+Shift+Tab
- **WHEN** focus is on Equation Canvas (zone `3`) after inserting a symbol from Palette (zone `2`) and the user presses `Ctrl+Shift+Tab`
- **THEN** keyboard focus jumps directly back to the Palette zone (restoring its last focused tile when available) without opening the `Alt` overlay

#### Scenario: Ctrl+Tab wraps from the last zone back to zone 1
- **WHEN** focus is on Status bar (the last zone of the active tab) and the user presses `Ctrl+Tab`
- **THEN** keyboard focus wraps to zone `1` of the active tab

### Requirement: Zone-scoped Tab and Shift+Tab traversal inside the active zone
With overlays, modals, dropdowns, and shortcut capture closed, `Tab` and `Shift+Tab` SHALL cycle enabled controls within the active zone with wraparound. Equation Canvas and LaTeX Source SHALL lock both keys as no-ops. In TikZ, `Tab`/`Shift+Tab` SHALL cycle `TikzHeader` buttons and CWL trash buttons within their zones, while focused code or template editors SHALL reserve them for indentation and offer `Alt+T`. Arrow keys SHALL NOT move focus outside Sidebar and Palette.

#### Scenario: Tab stays trapped inside Footer while arrow keys do not jump between ordinary buttons
- **WHEN** keyboard focus is on a button in Footer, Status bar, Batch Toolbar, Settings, or About and the user presses `ArrowLeft`, `ArrowRight`, `ArrowUp`, or `ArrowDown`, followed by `Tab` and `Shift+Tab`
- **THEN** the arrow keys leave focus unchanged on that button, while `Tab` and `Shift+Tab` cycle strictly among enabled controls within the active zone (wrapping at zone boundaries)

#### Scenario: Tab moves seamlessly through Settings cards and Keyboard Shortcuts
- **WHEN** keyboard focus is in Settings Content (zone `1`) and the user presses `Tab` past the upper settings cards into Keyboard Shortcuts, then presses `Shift+Tab`
- **THEN** `Tab` advances into Keyboard Shortcuts controls (Reset, Filter, Search, and visible shortcut actions) while scrolling focused controls into view, `Shift+Tab` returns back through the upper cards, and neither key escapes into the Status bar

#### Scenario: Canvas and LaTeX Source keep Tab and Shift+Tab as focus-locked no-ops
- **WHEN** Equation Canvas or LaTeX Source has focus and the `Alt` overlay is closed and the user presses `Tab` or `Shift+Tab`
- **THEN** neither text nor caret changes and focus remains locked on that editor surface

#### Scenario: Edit TikZ code without moving focus to Template
- **WHEN** the TikZ code input has focus and the user presses `Tab` or `Shift+Tab` with or without suggestions
- **THEN** the input indents or outdents, keeps focus and never accepts a suggestion or moves focus to the header bar
- **AND** `Ctrl+Tab` and `Ctrl+Shift+Tab` jump directly between `TikzHeader`, `TikzCode`, and `TikzPreview` while dismissing any code suggestions

#### Scenario: Toggle inline Template mode from the editor
- **WHEN** the user presses `Alt+T` in the TikZ code editor while controls are enabled
- **THEN** the left pane switches inline to **Template** mode, dismissing suggestions and focusing the template editor without activating the zone overlay
- **AND** pressing `Alt+T` again or saving via `Ctrl+S` returns to **TikZ code** and restores focus to the code editor

### Requirement: Two-mode keyboard interaction for numeric sliders and DragValue controls
Focusing a numeric slider or `DragValue` control (`Font size`, `Zoom`, `TikZ Zoom`, `TikZ Width`, `Overlay opacity`, `Canvas opacity`, `Batch Fixed Font Size`) via keyboard SHALL enter Adjust mode (displaying the normal control face with a focus ring rather than text-edit mode) where `ArrowUp`/`ArrowRight` increment and `ArrowDown`/`ArrowLeft` decrement. Pressing `Enter` SHALL enter manual text-edit mode, where `Enter` commits and `Esc` reverts the edit while returning focus to Adjust mode.

#### Scenario: Focused numeric slider adjusts with arrows and enters manual edit only on Enter
- **WHEN** the user focuses `Font size` or `Overlay opacity` via keyboard navigation, presses `ArrowRight`, `ArrowUp`, `ArrowLeft`, and `ArrowDown`, then presses `Enter`, types a new value, and presses `Enter` (or presses `Esc` to cancel)
- **THEN** initial focus shows the bar face with a focus ring without opening text-edit mode, `ArrowUp`/`ArrowRight` increment and `ArrowDown`/`ArrowLeft` decrement by one discrete step, pressing `Enter` opens manual text entry, pressing `Enter` commits the typed value and returns to Adjust mode, and pressing `Esc` restores the pre-edit value and returns to Adjust mode

### Requirement: Keyboard dropdown open, selection, and Escape dismissal
When a dropdown trigger or standalone Save split-format caret button has keyboard focus, pressing `Enter` SHALL open its option list and focus the selected option, `ArrowUp`/`ArrowDown` SHALL cycle options cleanly regardless of upward or downward popup placement while `Tab`/`Shift+Tab` stays trapped inside the list, `Enter` SHALL select and close, and `Esc` SHALL dismiss without changing the value while restoring focus to the trigger.

#### Scenario: Upward and downward dropdowns and Save format menus navigate cleanly with keyboard
- **WHEN** the user focuses an upward-opening dropdown (`Batch Target`, `TikZ Engine`), a downward dropdown (`Settings Category Filter`), or a standalone Save format menu caret via keyboard, presses `Enter`, navigates with `ArrowDown`/`ArrowUp`, presses `Tab`, and presses `Esc`
- **THEN** `Enter` opens the option list with the selected option focused, `ArrowDown`/`ArrowUp` wrap cleanly through all options, `Tab` does not escape behind the popup, and `Esc` hides the list without altering the value while restoring keyboard focus to the trigger button

### Requirement: Escape from Editor chrome zones returns to the last active editor surface
When on the Editor tab with no modal, overlay, popup, or manual numeric edit active and keyboard focus is inside a chrome zone (`Sidebar`, `Palette`, `Footer`, or `Status bar`), pressing `Esc` SHALL return keyboard focus to the most recently active editor surface (`Equation Canvas` or `LaTeX Source`) without triggering window close, while pressing `Esc` when focus is already on `Equation Canvas` SHALL retain its existing close/finish behavior.

#### Scenario: Escape from Editor chrome returns to Canvas or LaTeX Source
- **WHEN** the user was last editing in `LaTeX Source` (or `Equation Canvas`), jumps to `Sidebar`, `Palette`, `Footer`, or `Status bar`, and presses `Esc`
- **THEN** keyboard focus immediately returns to `LaTeX Source` (or `Equation Canvas`) without opening the Finish dialog, whereas pressing `Esc` while already focused on `Equation Canvas` continues to request close/finish

### Requirement: Palette 2D arrow navigation and Sidebar vertical arrow navigation
While keyboard focus is inside the Editor **Palette**, `ArrowLeft`, `ArrowRight`, `ArrowUp`, and `ArrowDown` SHALL move focus across the three-row tile grid and trailing matrix tool block alongside `Tab`/`Shift+Tab`, scrolling the palette horizontally whenever the focused tile would fall outside the viewport. While keyboard focus is inside the Editor **Sidebar**, `ArrowUp` and `ArrowDown` SHALL move focus vertically across category buttons alongside `Tab`/`Shift+Tab`.

#### Scenario: Arrow keys navigate the 3-row Palette and auto-scroll hidden columns into view
- **WHEN** keyboard focus is on a Palette tile in an overflowing category and the user presses `ArrowRight` repeatedly past the visible edge, then `ArrowDown`
- **THEN** focus moves across columns and rows in 2D grid order and the palette horizontal scroll offset updates so the focused tile remains fully visible

#### Scenario: Activating Palette vs Sidebar and Footer controls via keyboard
- **WHEN** the user activates a Palette tile with `Enter` or `Space`, versus activating a Sidebar category or Footer toggle button with `Enter` or `Space`
- **THEN** activating a Palette tile inserts its template, remembers that tile for subsequent returns, and restores focus to the active Equation Canvas or LaTeX Source, whereas activating a Sidebar or Footer button via keyboard keeps keyboard focus on that control

### Requirement: Theme-aware keyboard focus ring on focused controls
Keyboard-focused buttons, palette tiles, sidebar categories, dropdown triggers, checkboxes, and action controls across all five workspace tabs SHALL display a clearly visible focus ring derived from the active theme accent color, switching to a high-contrast border on accent-filled primary buttons so the focus ring remains legible in Light, Dark, and adaptive Image-background modes.

#### Scenario: Focused standard and primary buttons show legible theme-aware focus rings
- **WHEN** keyboard navigation focuses a standard button, palette tile, or status navigation icon, and then moves focus to the primary `Save` button in Light, Dark, or adaptive Image-background mode
- **THEN** the standard control renders a visible accent-colored focus ring and the accent-filled primary `Save` button renders a high-contrast focus border that does not blend into the button fill

### Requirement: Modal, shortcut recorder, and popup input precedence
When a centered modal dialog (`ModalInput`), the Settings shortcut recorder, an inline `\command` popup, the Pin picker, or an open dropdown menu is active, `Alt` zone overlay activation and `Ctrl+Tab`/`Ctrl+Shift+Tab` zone switching SHALL be suppressed so the active overlay, modal, or recorder retains exclusive ownership of keyboard input.

#### Scenario: Open modal keeps ModalInput Tab trap and blocks Alt overlay
- **WHEN** the Custom Matrix or Finish modal is open and the user taps `Alt`, presses `Ctrl+Tab`, or presses `Tab`/`Shift+Tab`
- **THEN** the zone overlay does not open, `Ctrl+Tab` does not move focus behind the modal, and `Tab`/`Shift+Tab` continue cycling within the modal's enabled controls

### Requirement: Baseline-aware close confirmation for Edit vs Insert sessions
The desktop application SHALL track whether the initial/saved equation baseline began empty (`saved_empty`) alongside `saved_xml`, `saved_font`, and `saved_mode`, and SHALL display **Finish current equation** only when a batch job is running or the active state is dirty relative to that baseline. Empty Insert/standalone sessions returning to empty SHALL close without prompting, whereas modifying or clearing a pre-existing Edit equation SHALL prompt.

#### Scenario: Empty Insert or standalone equation closes without confirmation even when font size or target changes
- **WHEN** the editor opened with an empty baseline (`saved_empty == true`), no batch job is running, and both the **Equation canvas** and **LaTeX source** are empty (including after typing and deleting back to empty, or changing `font_pt` / `target`)
- **THEN** closing the window or resolving pending close/next skips **Finish current equation** and exits or cancels cleanly

#### Scenario: Deleting a pre-existing Edit equation still triggers Finish current equation
- **WHEN** the session opened with a pre-existing equation (`saved_empty == false`) and the user edits it or clears the **Equation canvas** and **LaTeX source** to empty
- **THEN** attempting to close or switch sessions displays **Finish current equation**

### Requirement: Centered modal presentation with non-dismissing backdrop
The **Finish current equation**, **Custom matrix**, and **Shortcut conflict** dialogs SHALL render using centered `egui::Modal` presentation with a full-viewport dimming backdrop, and clicking outside the dialog onto the backdrop SHALL keep the modal open without modifying application state.

#### Scenario: Finish current equation opens centered over a dimmed backdrop
- **WHEN** the user attempts to close the window or switch to a queued session while unsaved edits or an active batch job exist
- **THEN** **Finish current equation** renders centered in the viewport over a full-window dimming backdrop rather than in the top-left corner

#### Scenario: Clicking outside either modal onto the backdrop does nothing
- **WHEN** **Finish current equation** or **Custom matrix** is open and the user clicks on the darkened backdrop outside the modal frame
- **THEN** the modal remains open and no save, discard, insert, or cancel action is triggered

#### Scenario: Clicking outside Shortcut conflict onto the backdrop does nothing
- **WHEN** **Shortcut conflict** is open and the user clicks on the darkened backdrop outside the modal frame
- **THEN** the modal remains open and no replace, swap, or cancel action is triggered

### Requirement: Unified modal layout, uniform padding, and equal-height action buttons
Centered desktop modals SHALL render on a borderless `panel_bg` frame with uniform `20px` inner padding, `30px` (`BUTTON_HEIGHT`) action buttons with `>= 80px` minimum width and `16px × 6px` internal padding, `12px` horizontal button gaps, `12px` heading-to-body spacing, and `18px` vertical separation above the action row, preserving each modal's existing alignment.

#### Scenario: Finish current equation uses a centered heading without a redundant subtitle and equal-height buttons
- **WHEN** **Finish current equation** opens while no batch conversion is running
- **THEN** `"Finish current equation"` is centered horizontally inside a compact balanced borderless `panel_bg` modal frame (`>= 240px` inner width fitted cleanly to the button row) with uniform `20px` four-side padding, the descriptive subtitle `"Save your changes, discard them, or continue editing."` is omitted, `18px` vertical space separates the heading from the action row, and `Save`, `Discard`, and `Cancel` are horizontally centered and aligned vertically at `30px` height, `>= 80px` width, `16px × 6px` internal padding, and `12px` horizontal gaps

#### Scenario: Custom matrix uses a centered heading, spaced two-column grid, unified dropdown widths, and right-aligned actions
- **WHEN** **Custom matrix** opens
- **THEN** `"Custom matrix"` is centered horizontally inside a compact balanced borderless `panel_bg` modal frame (`>= 260px` inner width with uniform `20px` four-side padding), `12px` vertical space separates the heading from the grid, the label and control columns are separated by `32px` horizontal spacing with `Rows`, `Columns`, and the `156px`-wide `Delimiters` `ComboBox` (without an `Alignment` selector), and `Save` and `Cancel` are right-aligned below `18px` vertical spacing at `30px` height, `>= 80px` width, `16px × 6px` internal padding, and `12px` horizontal gap

#### Scenario: Shortcut conflict matches Custom matrix padding and button geometry
- **WHEN** **Shortcut conflict** opens
- **THEN** it renders centered inside a borderless `panel_bg` modal frame with uniform `20px` four-side padding, a centered heading followed by `12px` spacing and concise conflict details, and right-aligned action buttons below `18px` vertical spacing at `30px` height, `>= 80px` width, `16px × 6px` internal padding, and `12px` horizontal gaps

#### Scenario: Remove pinned formula and Batch outcome details share modal button geometry while keeping existing alignment
- **WHEN** **Remove pinned formula** or **Batch outcome details** opens
- **THEN** both render on the borderless `panel_bg` modal frame with `20px` inner padding, `18px` vertical spacing above the action row, and `30px`-tall, `>= 80px`-wide, `16px × 6px`-padded action buttons spaced `12px` apart, with **Remove pinned formula** keeping centered heading and centered actions (`Remove`, `Cancel`) and **Batch outcome details** keeping left-aligned heading and left-aligned actions (`Open folder`, `Close`)

### Requirement: Escape key cancels or continues editing cleanly
`Escape` SHALL cancel the active editor or shortcut modal non-destructively and restore its appropriate focus, unless busy save/cancel work or an inner dropdown prevents dismissal. Opening **Finish current equation** with `Escape` SHALL NOT dismiss it in the same frame.

#### Scenario: Escape respects modal focus destinations and dismissal exceptions
- **WHEN** the user presses `Escape` in **Finish current equation**, **Custom matrix**, **Shortcut conflict**, or on the **Equation canvas**
- **THEN** Pressing `Escape` while **Finish current equation**, **Custom matrix**, or **Shortcut conflict** is open SHALL dismiss the modal as a non-destructive cancel action and restore focus appropriately (`Equation canvas` / `LaTeX source` for editor modals, or the Settings shortcuts view for **Shortcut conflict**), except when an in-flight save/cancel request (`busy`) blocks dismissal or an inner dropdown popup (`ComboBox`) is currently open, and pressing `Escape` on the **Equation canvas** to open **Finish current equation** SHALL NOT immediately dismiss it on the same frame.

#### Scenario: Escape dismisses Finish current equation as Continue editing
- **WHEN** **Finish current equation** is open (either from clicking window close, switching sessions, or pressing `Escape` on a previous frame) and the user presses `Escape` while not `busy`
- **THEN** the pending close/next intent is cleared (matching the `Cancel` action), the equation remains intact for continued editing, and editor focus is restored

#### Scenario: Escape on Equation canvas opens Finish current equation without self-closing
- **WHEN** the equation has unsaved changes, the **Equation canvas** is focused, and the user presses `Escape`
- **THEN** **Finish current equation** opens and stays open until the user acts on it

#### Scenario: Escape closes Custom matrix unless a ComboBox dropdown is open
- **WHEN** **Custom matrix** is open with no dropdown popup open and the user presses `Escape`
- **THEN** **Custom matrix** closes without inserting a matrix and restores editor focus; if a `ComboBox` dropdown inside **Custom matrix** is open, `Escape` closes only the dropdown first

#### Scenario: Escape closes Shortcut conflict without changing shortcuts
- **WHEN** **Shortcut conflict** is open and the user presses `Escape`
- **THEN** **Shortcut conflict** closes without modifying any shortcut bindings

### Requirement: Initial primary-button focus and trapped keyboard navigation in modals
On opening a centered desktop modal, the application SHALL focus its default action button (highlighting it with `selected_bg` / `selected_fg`), trap `Tab` / `Shift+Tab` within enabled modal controls, move between horizontal action buttons with `ArrowLeft` / `ArrowRight`, and activate the focused button with `Enter` or `Space`.

#### Scenario: Modal primary focus follows the dialog and batch state
- **WHEN** **Finish current equation**, **Custom matrix**, **Shortcut conflict**, **Remove pinned formula**, or **Batch outcome details** opens or receives keyboard navigation
- **THEN** the desktop application focuses the default action button (`Save`, or `Stop batch` when a batch job is running; `Save` in **Custom matrix**; `Replace` or `Cancel` in **Shortcut conflict**; `Remove` in **Remove pinned formula**; `Close` in **Batch outcome details**), highlights whichever action button currently holds focus with `selected_bg` / `selected_fg`, traps `Tab` / `Shift+Tab` within enabled modal controls, moves focus horizontally across modal action buttons on `ArrowLeft` / `ArrowRight`, and activates the focused button on `Enter` or `Space`

#### Scenario: Finish current equation starts focused on Save and supports Tab, ArrowLeft/Right, and Enter
- **WHEN** **Finish current equation** opens with `Save`, `Discard`, and `Cancel` enabled
- **THEN** `Save` receives initial keyboard focus (rendered with `selected_bg` / `selected_fg`), `Tab` / `ArrowRight` and `Shift+Tab` / `ArrowLeft` cycle focus and the tinted highlight across `Save`, `Discard`, and `Cancel` without escaping behind the modal, and pressing `Enter` activates whichever button is currently focused

#### Scenario: Finish current equation focuses Stop batch while a batch conversion is running
- **WHEN** **Finish current equation** opens while `batch_running` is true and the equation action row is disabled
- **THEN** `Stop batch` receives initial focus (rendered with `selected_bg` / `selected_fg`) and `Tab` stays on `Stop batch` until the batch stops

#### Scenario: Custom matrix starts focused on Insert matrix and preserves DragValue/ComboBox arrow behavior
- **WHEN** **Custom matrix** opens
- **THEN** `Save` receives initial focus (rendered with `selected_bg` / `selected_fg`) so `Enter` inserts the configured matrix immediately and `ArrowLeft`/`ArrowRight` toggles focus and highlight between `Save` and `Cancel`, while `Tab`/`Shift+Tab` cycles across all enabled modal controls (`Rows`, `Columns`, `Delimiters`, `Save`, `Cancel`) and `ArrowLeft`/`ArrowRight` remain available to `DragValue` or an open `ComboBox` when those controls are active

#### Scenario: Shortcut conflict traps Tab and Arrow navigation across its action buttons
- **WHEN** **Shortcut conflict** opens
- **THEN** its default button (`Replace`, or `Cancel` for reserved system shortcuts) receives initial focus (rendered with `selected_bg` / `selected_fg`), `Tab`/`Shift+Tab` and `ArrowLeft`/`ArrowRight` cycle focus and highlight across the modal's enabled buttons (`Swap` when present, `Replace` when present, `Cancel`), and `Enter`/`Space` activates the focused button

### Requirement: Borderless focus-follows-accent dialog action buttons
Action buttons across all centered desktop modals SHALL render borderless (`Stroke::NONE` in every state) with neutral styling at rest and Settings-style tinted-accent styling (`selected_bg` / `selected_fg`) following keyboard focus, while non-dialog workspace buttons keep their existing primary and standard styles.

#### Scenario: Focused dialog action button highlights with Settings-style accent tint without borders
- **WHEN** any centered desktop modal (**Finish current equation**, **Custom matrix**, **Shortcut conflict**, **Remove pinned formula**, or **Batch outcome details**) opens or keyboard focus moves across its enabled action buttons (`Tab`, `Shift+Tab`, `ArrowLeft`, `ArrowRight`) in Light mode, Dark mode, or adaptive Image-background accent mode
- **THEN** the focused action button renders borderless with `selected_bg` fill and `selected_fg` text (shifting to `selected_hover_bg` when hovered or pressed), while unfocused enabled action buttons render borderless with neutral `control_bg` fill and `text_primary` text

#### Scenario: Hovering an unfocused dialog action button stays visually distinct from keyboard focus
- **WHEN** one modal action button holds keyboard focus and the user hovers the pointer over a different unfocused modal action button
- **THEN** the keyboard-focused button retains `selected_bg` / `selected_fg` and the hovered unfocused button transitions borderless to neutral `control_hover_bg` / `text_primary` without stealing keyboard focus

#### Scenario: Disabled dialog action buttons use muted borderless styling
- **WHEN** modal action buttons are disabled (such as `Save`, `Discard`, and `Cancel` in **Finish current equation** while a batch job is running)
- **THEN** the disabled buttons render borderless with `control_disabled_bg` fill and `text_disabled` text while the enabled focused button (`Stop batch`) renders with `selected_bg` / `selected_fg`

### Requirement: Standalone dialogs apply persisted settings sanitization and adaptive accent resolution
When launching standalone `eqntide-desktop --dialog` windows, the desktop application SHALL sanitize loaded `settings.json` values using the same validation rules as the main desktop window and resolve the active accent color consistently with main-window background accent preferences.

#### Scenario: Out-of-range or malformed persisted values are sanitized before rendering standalone dialog
- **WHEN** `settings.json` contains out-of-range opacity, invalid accent strings, or unrecognized enum values and `eqntide-desktop --dialog` opens
- **THEN** the dialog loads sanitized fallback settings matching the main application's validation rules and applies the active accent consistently without panicking

### Requirement: Quiet idle status bar without onboarding hints or spinner animation
The desktop application SHALL retain a vertically centered `40px` status bar with empty initial text and a static accent-colored bridge readiness circle. It SHALL show background-import progress, omit spinners and routine hints or confirmations, and keep status text in standard primary or error colors.

#### Scenario: Status bar appearance remains quiet during idle and busy states
- **WHEN** the desktop status bar renders at startup, during editing, during a busy operation, or during background-image import
- **THEN** The desktop application SHALL preserve the `40px` bottom status bar height, initialize the status message to empty, vertically center all status bar items (the sidebar label toggle, view navigation buttons, readiness dot, other buttons, and text), render the bridge readiness indicator as a static vector circle (filled when connected, stroked when disconnected) colored with the active theme accent color without a spinner or `"Working…"` prefix when `self.busy` is true, display `"Importing background image…"` in the status bar while a background image import is running (`self.background_importing`), and SHALL NOT display persistent onboarding hints or routine editing confirmations, while keeping status message text in standard primary or error colors.

#### Scenario: Launching desktop application in standalone mode shows no status message
- **WHEN** the desktop application launches without an active Office session, error, background import, or compatibility warning
- **THEN** the bottom status bar renders at `40px` height with the four navigation controls followed by the vertically centered accent-colored vector bridge readiness circle (and `Retry` if disconnected) and empty message text

#### Scenario: Bridge readiness circle tracks the active theme or background accent color
- **WHEN** the active theme accent changes (between Light mode, Dark mode, default Ayu accent, or an image-derived adaptive accent)
- **THEN** the status bar bridge readiness circle renders in that active accent color while any status text continues using standard primary or error foreground colors

#### Scenario: Background image import progress displays in the status bar
- **WHEN** a custom background image import is in progress (`self.background_importing` is true)
- **THEN** the bottom status bar displays `"Importing background image…"` without rendering importing status text inside Settings

#### Scenario: Asynchronous busy operations do not render a spinner animation
- **WHEN** `self.busy` is true (such as loading an Office session, saving `.mathml`, or returning/canceling a session)
- **THEN** the status bar displays no `ui.spinner()` animation or `"Working…"` prefix, leaving the normal static vector bridge readiness circle in place

#### Scenario: Committing or canceling inline LaTeX commands or inserting custom matrices leaves status empty
- **WHEN** the user commits a valid `\command`, cancels the command popup with `Esc`, or inserts a custom matrix from the matrix dialog without errors or target warnings
- **THEN** `self.status` remains empty rather than displaying `"Inserted LaTeX command."`, `"Canceled LaTeX command."`, or `"Inserted R × C matrix."`

#### Scenario: Status text and readiness dot share the vertical centerline
- **WHEN** the status bar displays any status message, `LaTeX error: ...`, `Warning: ...`, `"Importing background image…"`, or compact button (`Retry`, `Next session`) alongside the bridge readiness dot
- **THEN** the vector dot, compact buttons, and text label are vertically centered within the `40px` status bar

### Requirement: Automatic clearing of stale status messages on subsequent edits
When the user modifies the equation, edits `LaTeX source`, loads a new equation, opens an inline `\command` buffer, or edits/cancels/dismisses an active command buffer after an invalid command error, the desktop application SHALL clear any prior `self.status` message so transient notices or resolved/canceled errors do not persist.

#### Scenario: Editing the equation clears a prior save or validation notice
- **WHEN** `self.status` holds a prior message such as `"Saved."`, `"Wait for valid LaTeX before saving."`, or `"Place the caret inside a matrix first."` and the user types on the Equation canvas, clicks a palette item, or edits `LaTeX source`
- **THEN** `self.status` is cleared immediately upon the edit

#### Scenario: Editing, backspacing out of, or canceling the command popup clears its prior invalid-command error from status
- **WHEN** `commit_command` fails (e.g. `\text` followed by `Enter`) and sets `command_error` / `status`, and the user then presses `Backspace` (including backspacing until the popup closes), presses `Esc`, types/edits in the popup, or clicks away from the popup
- **THEN** both `command_error` and the matching `self.status` error message clear immediately so no stale plain-text error remains in the status bar

#### Scenario: Loading an Office session displays concise session context after load
- **WHEN** the desktop application activates an Office editing session
- **THEN** the status bar displays `"Office session — Save to return"`, and clears that notice once the user begins editing the equation

### Requirement: Preservation of actionable errors, warnings, and major outcomes
Streamlining status messages SHALL preserve actionable diagnostics, active-target compatibility warnings, progress, validation failures, operational errors, and final outcomes. The readiness dot SHALL remain unchanged, and MathType output SHALL suppress OMML-only warnings.

#### Scenario: Status simplification retains actionable messages and outcome text
- **WHEN** an error, compatibility warning, active progress state, blocking validation, operational failure, or final outcome is available for display
- **THEN** Streamlining idle and routine messages SHALL preserve `LaTeX error: ...` diagnostics, compatibility `Warning: ...` banners for the active output target, active progress states (`"Updating equation…"`, `"Returning the result to Office…"`), blocking save/matrix validation messages, operational I/O or bridge errors, and final outcomes (`"Saved."`, `"Batch finished."`, `"Batch stopped."`), while keeping the accent-colored bridge readiness dot unchanged and suppressing cross-target OMML warnings when `MathType` is the active target.

#### Scenario: Actionable errors and compatibility warnings remain visible until resolved
- **WHEN** an invalid LaTeX input, unsupported construct for the active output target (`OMML` when `OMML` is active, or `MathType` when `MathType` is active), blocked save attempt, or session/bridge failure occurs
- **THEN** the status bar continues to display the corresponding error, warning, or blocking reason according to the existing priority order

#### Scenario: MathType target suppresses OMML-only compatibility warnings
- **WHEN** `MathType` is the active output target and the equation is supported by MathType but contains a construct not supported in OMML
- **THEN** the status bar does not display an OMML compatibility warning such as `"Warning: ... is not supported in OMML (MathType target active)."`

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

### Requirement: Sidebar label visibility toggle
In the editor, the first status bar button SHALL switch the sidebar between labeled and icon-only modes. In the editor it SHALL show `layout-sidebar-left-collapse` when labels are visible and `layout-sidebar-left-expand` when labels are hidden. In secondary views it SHALL show `pencil` and return to the editor using the Back action. Each mode SHALL expose an action tooltip.

#### Scenario: Toggling labels preserves the editor state
- **WHEN** the user activates the sidebar toggle in the editor
- **THEN** the sidebar switches mode immediately and restores keyboard focus to the active editor surface while preserving the selected category and equation

#### Scenario: Pencil returns from a secondary view
- **WHEN** the user activates the pencil button in Batch DOCX, Settings, or About
- **THEN** the equation editor opens with the configured startup focus, preserving the selected sidebar mode and unsaved equation

### Requirement: Single-source-of-truth locale catalog structure
The repository SHALL store all desktop UI, catalog, and Office/WPS add-in translations under `locales/` containing `manifest.json` and per-language JSON catalog files (`desktop.json`, `palette.json`, and `addin.json`), enabling developers to add, edit, or remove languages and keys without duplicating translation sources across Rust, VBA, or JavaScript modules.

#### Scenario: Adding a new language requires only locale catalog data
- **WHEN** a developer adds a new language entry to `locales/manifest.json` along with its `locales/<code >/desktop.json`, `locales/<code >/palette.json`, and `locales/<code >/addin.json` files and runs the add-in locale sync script and build
- **THEN** the new language is registered in desktop Settings and available for add-in locale generation without duplicating manual translation tables

#### Scenario: Removing or mistyping a key fails at compile or test time
- **WHEN** a developer removes a key from `locales/en/desktop.json` or `locales/en/addin.json` while a UI module or add-in references it, or introduces an unknown key or mismatched placeholder in a non-English locale file
- **THEN** compilation or the automated localization validation test fails immediately identifying the offending key

### Requirement: Full English, Vietnamese, and Russian desktop localization
The desktop application SHALL ship complete English (`en`, default), Vietnamese (`vi`), and Russian (`ru`) translations covering all user-facing UI strings, palette labels, and standalone add-in notification dialogs, and SHALL synchronize the active language code to `<data_local_dir>/ui.language` on startup and settings save without modifying installed WPS `jsaddons` directories.

#### Scenario: Switching to Vietnamese or Russian translates the entire desktop UI immediately
- **WHEN** the user selects `Tiếng Việt` or `Русский` under **Language** in **Settings**
- **THEN** every visible desktop view, control label, tooltip, modal dialog, status message, palette group, catalog item label, and the window title updates immediately to the selected language without restarting the application
- **AND** `<data_local_dir>/ui.language` is updated with the selected language code without modifying WPS `jsaddons` directories

#### Scenario: Switching back to English restores canonical English text
- **WHEN** the user switches **Language** from `Tiếng Việt` or `Русский` back to `English`
- **THEN** all desktop UI strings, catalog labels, tooltips, and the window title immediately return to English
- **AND** `<data_local_dir>/ui.language` updates to `en` without modifying WPS `jsaddons` directories

#### Scenario: Add-in notification dialogs follow the saved desktop language
- **WHEN** an Office or WPS add-in posts a structured notice while the saved desktop language is English, Vietnamese, or Russian
- **THEN** `eqntide-desktop --dialog` renders the notification title, message, conversion count labels, and action buttons in that language

### Requirement: Per-key fallback to English for partial translations
When a non-English locale omits a key or leaves a catalog label untranslated, the desktop localization layer SHALL fall back cleanly to the English (`en`) string for that key while rendering all other translated keys in the active language.

#### Scenario: Missing key in a partial locale falls back to English
- **WHEN** a lookup requests a desktop or palette key not defined in a non-English locale
- **THEN** the lookup returns the corresponding English text rather than panicking, showing an empty string, or leaking a raw internal key

### Requirement: Language selector card in Settings
The Settings view SHALL display a **Language** card positioned directly after **Appearance** (`Light` / `Dark`) and before **Icon style**, presenting each registered language as a selectable option button labeled with its native display name (e.g., `English`, `Tiếng Việt`, `Русский`) styled identically to the other Settings option selectors and with hover tooltips on each language button.

#### Scenario: Language card appears directly after Appearance with selectable buttons
- **WHEN** the user opens **Settings**
- **THEN** the **Language** card appears immediately below **Appearance** with selectable option buttons for `English` (selected by default on fresh install), `Tiếng Việt`, and `Русский`, styled consistently with `Light` / `Dark`

### Requirement: Localized search in Keyboard Shortcuts and command completion
When a non-English language is active, Keyboard Shortcuts search and LaTeX command completion SHALL continue matching LaTeX control words and canonical English labels while also matching localized labels.

#### Scenario: Searching by localized or English label finds matching shortcuts
- **WHEN** the active language is Vietnamese or Russian and the user searches in **Keyboard Shortcuts** using either a localized label substring, an English label substring, or a LaTeX command
- **THEN** the matching palette shortcut rows are displayed

### Requirement: Consistent UI and mathematical terminology across locales
All shipped locale catalogs (`en`, `vi`, `ru`) SHALL use one consistent term per UI concept across `desktop.json`, `palette.json`, and `addin.json`, including matching Ribbon action names (`Toggle LaTeX` / `Chuyển đổi LaTeX` / `Преобразовать LaTeX` and `Batch Converter` / `Chuyển đổi hàng loạt` / `Пакетная обработка`) between Ribbon UI and add-in notification messages.

#### Scenario: Shipped locale catalogs use consistent UI surface and action terms
- **WHEN** desktop tooltips, hints, settings labels, dialogs, palette labels, and Office/WPS Ribbon labels or notices are displayed in English, Vietnamese, or Russian
- **THEN** each recurring UI surface and action uses its standardized term consistently across desktop and add-in catalogs

### Requirement: Structured localized worker status messages and aligned locale code validation
Background worker status and error messages in the desktop application SHALL carry structured localization keys rather than reverse-matching raw English strings back into translation keys, and desktop build-time locale-code validation SHALL follow the same language-code syntax rule used by add-in localization tooling.

#### Scenario: Worker failures localize directly in active desktop language
- **WHEN** a session, batch, or background worker reports an error while the active desktop language is English, Vietnamese, or Russian
- **THEN** the desktop status bar renders the localized message from structured key/argument payloads without matching English string templates

#### Scenario: Desktop build and add-in tooling accept the same locale code format
- **WHEN** `locales/manifest.json` declares a valid lowercase locale code containing ASCII letters, digits, hyphens, or underscores
- **THEN** both desktop build-time code generation and add-in localization synchronization validate the code under the same rule

### Requirement: WPS opens a keyboard-ready editor
Insert and Edit in Windows WPS Writer and Presentation SHALL open the requested equation session in the foreground with its input ready for typing.

#### Scenario: Cold start
- **WHEN** the user invokes either command while the desktop application is closed
- **THEN** EqnTide appears above WPS and the first character typed when the editor is ready edits the equation without a click

#### Scenario: Existing window
- **WHEN** the user invokes either command with an idle EqnTide window behind WPS
- **THEN** that window comes forward and accepts equation input without a click

### Requirement: Installer launch activates the desktop
The Windows installer SHALL open a keyboard-ready foreground EqnTide window when the user selects the launch option.

#### Scenario: Finish setup from Explorer
- **WHEN** the user finishes installation with Launch EqnTide selected
- **THEN** the visible EqnTide window receives keyboard input without selecting it in the taskbar

### Requirement: Automatic software renderer selection for CPU-only adapters
The desktop application SHALL inspect available graphics adapters (or explicit `--software` / `--wgpu` / `--glow` flags and `EQNTIDE_RENDERER` overrides) at startup and SHALL select the direct CPU 2D software rendering backend whenever no hardware-accelerated `wgpu` adapter is available or the selected adapter reports `DeviceType::Cpu` (such as Windows `Microsoft Basic Render Driver` / WARP or Linux `llvmpipe`/`lavapipe`), unless an explicit override forces `wgpu` or `glow`.

#### Scenario: Windows VM without GPU acceleration routes to CPU software backend
- **WHEN** `eqntide-desktop` starts on Windows without an explicit renderer override and `wgpu` only exposes `Microsoft Basic Render Driver` (`DeviceType::Cpu`)
- **THEN** the application MUST initialize the CPU 2D software renderer instead of creating a DX12 WARP swapchain

#### Scenario: Hardware GPU or explicit override uses hardware-accelerated backend
- **WHEN** `eqntide-desktop` detects a hardware GPU adapter (`DiscreteGpu`, `IntegratedGpu`, or hardware-backed `VirtualGpu`) or receives `--wgpu` / `EQNTIDE_RENDERER=wgpu`
- **THEN** the application MUST use the `wgpu` renderer configured with low-latency presentation (`AutoNoVsync` unless overridden, `desired_maximum_frame_latency = Some(1)`)

#### Scenario: Explicit software override forces CPU 2D renderer
- **WHEN** `eqntide-desktop` is launched with `--software` or `EQNTIDE_RENDERER=software`
- **THEN** the application MUST launch using the CPU 2D software renderer regardless of host GPU hardware

### Requirement: Direct CPU 2D framebuffer rendering preserves desktop parity
The CPU 2D software backend SHALL rasterize `egui` tessellated primitives and texture updates directly into an in-memory pixel buffer and present via native 2D window surface blitting (`softbuffer`) while preserving `#![forbid(unsafe_code)]`, HiDPI `pixels_per_point` scaling, AccessKit tree updates, IME input, equation canvas rendering, and window resize/occlusion handling.

#### Scenario: Window resize and DPI scaling update software surface cleanly
- **WHEN** the window is resized or its scale factor changes while running on the CPU software renderer
- **THEN** the backing pixel buffer MUST resize to match non-zero physical surface dimensions and render crisp UI at the current `pixels_per_point` without crashing on zero-sized or minimized states

#### Scenario: Idle and unchanged frames skip redundant CPU rasterization
- **WHEN** no `egui` shapes, texture deltas, surface dimensions, scale factor, or clear color have changed (including window-drag `Moved` events and redundant OS exposes)
- **THEN** the runner MUST skip re-tessellating and re-rasterizing the UI until an input or state change occurs

### Requirement: Responsive unthrottled input and repaint scheduling
The desktop event loop SHALL process pointer motion, hover transitions, keyboard typing, scrolling, and `egui` multi-pass `RequestRepaint` events without artificial settle delays or frame-rate caps that freeze hover feedback or delay typing responses.

#### Scenario: Hovering and typing schedule immediate UI updates without artificial settle delays
- **WHEN** the user moves the pointer across palette/sidebar controls or types in the equation canvas or LaTeX source box
- **THEN** the runner MUST deliver events and process `RequestRepaint` without imposing `HOVER_SETTLE_DELAY` or `frame_cap` delays

### Requirement: Dependency policy compliance gate with fallback removal of ineffective throttling
Any newly introduced software-rendering crates SHALL pass `cargo deny --all-features --workspace --locked check advisories licenses bans sources` across all configured workspace targets without weakening `deny.toml` rules; if compliance fails during implementation, the software-backend integration SHALL be aborted and the ineffective VM throttling workarounds SHALL still be removed cleanly.

#### Scenario: Dependency audit passes before retaining software backend
- **WHEN** `hdrshot-egui-backend` and `softbuffer` are added to `apps/desktop/Cargo.toml` and resolved in `Cargo.lock`
- **THEN** `cargo deny --all-features --workspace --locked check advisories licenses bans sources` MUST exit zero with no unapproved licenses, wildcard versions, or unignored `unmaintained`/`unsound` advisories

### Requirement: Bounded native desktop idle work
The desktop application SHALL wait for input, pending work, or an intentional visual deadline when idle. Focused caret blinking SHALL remain functional without a continuous redraw loop when enabled by the active visuals and GPU profile. The existing `VirtualGpu` and `Software` policy SHALL retain a steadily visible focused caret with blinking disabled. A repaint request already fulfilled by later UI work SHALL NOT perpetuate redundant redraws.

#### Scenario: Empty focused canvas settles to intentional caret updates
- **WHEN** an empty canvas has focus, caret blinking is enabled, and input, startup tasks, animations, and tooltip transitions have settled
- **THEN** ongoing UI updates occur only for intentional caret transitions or newly arriving work, without continuous UI passes or presentations between those transitions

#### Scenario: GPU profile with blinking disabled retains a steady caret
- **WHEN** the active `VirtualGpu` or `Software` profile disables blinking and the canvas is focused with no pending work or visual transitions
- **THEN** the caret remains steadily visible without scheduling blink-only UI updates
- **AND** typing, pointer input, and background delivery remain responsive under that profile's existing animation policy

#### Scenario: Hover settles after feedback is displayed
- **WHEN** the pointer remains stationary over a sidebar item or palette tile after hover feedback and tooltip transitions finish
- **THEN** the application returns to bounded idle work without losing hover feedback or continuously redrawing the unchanged control

#### Scenario: Editing and category switching return to idle
- **WHEN** the user types a formula or changes a palette category and the resulting parse, render, layout, and visual transitions finish
- **THEN** the application returns to waiting for input, pending work, or the next intentional visual deadline

#### Scenario: Fulfilled repaint requests do not restart rendering
- **WHEN** an outstanding repaint request has already been fulfilled by subsequent UI work
- **THEN** receiving that stale request does not start an unnecessary sequence of UI updates or presentations

### Requirement: Inactive native windows suspend visual-only work
The desktop application SHALL suspend caret animation when its window loses focus and suspend visual-only rendering while minimized or reported occluded. Background work and window activation SHALL remain serviceable, and restoring focus or visibility SHALL promptly refresh the current UI.

#### Scenario: Focus loss stops caret-only wakeups
- **WHEN** the editor window loses focus and has no pending background work or other visual transitions
- **THEN** caret blinking does not continue waking the UI and returning focus restores the active profile's caret behavior, resetting the blink phase when blinking is enabled and retaining a steady visible caret when disabled

#### Scenario: Minimized window still processes activation and background completion
- **WHEN** a minimized or reported-occluded editor receives a background completion or activation request
- **THEN** it processes the event without a continuous hidden rendering loop and displays current state promptly when restored

### Requirement: Reproducible native idle resource verification
Desktop resource verification SHALL exercise the production native event loop with real mouse/keyboard input, verify UI states, isolate user settings, and compare matched before/after release builds. Results SHALL distinguish CPU per core, actual file writes, preference changes, UI passes, presentations, and interrupted samples. Reports SHALL separate qualitative observations from controlled measurements.

#### Scenario: Repeatable automated native benchmark
- **WHEN** the desktop idle benchmark runs on a supported interactive session
- **THEN** it repeats the same recorded input sequence and settled measurement intervals for both builds, records environment and UI-state evidence, and excludes samples disturbed by unrelated input or failed state transitions
- **AND** the report identifies OS, build, renderer, adapter, GPU profile, blink policy, and evidence source for each configuration

#### Scenario: Windows VM observation stays distinct from measured acceptance
- **WHEN** a user reports low idle CPU on a Windows VM without a recorded build/profile and matched resource samples
- **THEN** the report is retained as qualitative Windows VM coverage without assigning Linux measurements or a measured before/after reduction to Windows
- **AND** native-GPU Windows, IME, focus, and restoration checks remain explicitly unverified until exercised on the corresponding configuration

#### Scenario: Diagnostic activity does not masquerade as idle disk writes
- **WHEN** a settled idle interval is measured with diagnostics enabled
- **THEN** measurements are buffered until the interval ends and reports distinguish application file writes from IPC wakeups and report export writes

#### Scenario: Idle optimization preserves interactive behavior
- **WHEN** the user types, moves across controls, scrolls, composes text through an IME, or restores the editor after idle
- **THEN** input and visual feedback remain responsive without artificial settle delays or a frame-rate cap introduced to conceal unnecessary idle activity

### Requirement: Native redraws preserve pending work
Desktop SHALL restore exposed pixels while retaining pending visual deadlines and delivering queued edits, activation and background events. Duplicate notifications for a pending redraw SHALL share a delivery when the window can receive it.

#### Scenario: An exposure precedes a timer
- **WHEN** the OS exposes unchanged content before a scheduled caret transition or zoom settle
- **THEN** the current picture is recoverable and the transition still occurs without further input

#### Scenario: Work arrives during redraw
- **WHEN** input or a background completion arrives before an outstanding redraw is delivered
- **THEN** the next UI reflects the latest work and required layout follow-ups remain available

### Requirement: Responsive interactive rendering
The editor SHALL avoid repeated work on unchanged equation pixels and allow zoom feedback to proceed during routine settings writes across wgpu, software and Glow.

#### Scenario: Rapid zoom followed by close
- **WHEN** a sequence of canvas zoom changes is followed by a normal exit
- **THEN** visual updates can proceed while earlier saves complete and the final zoom is persisted atomically before shutdown

#### Scenario: Repeated exposure with intact software pixels
- **WHEN** an unchanged software frame needs presentation and the surface still contains the last complete image
- **THEN** the image is reused without rasterizing the full scene again

#### Scenario: Edits supersede a pending zoom refresh
- **WHEN** a keyboard edit and a zoom refresh are due in the same UI pass
- **THEN** the edited equation is rendered at current density without first uploading the obsolete zoom result

### Requirement: Frame pacing evidence
Desktop release benchmarks SHALL distinguish UI activity, rendering work, presentation attempts and idle work and allow comparison with the frame budgets for 60, 120 and 144 Hz.

#### Scenario: Comparing renderers
- **WHEN** a developer evaluates an input sequence
- **THEN** results identify the workload and backend, report available latency percentiles and explicitly distinguish unmeasured display behavior

### Requirement: Comparable active scrolling measurements
Release comparisons SHALL distinguish active scrolling, blocked input and recovery for the palette and dropdowns. Reports SHALL separate process CPU, GPU activity where observable, UI work, rendering and input response by environment and renderer. Resource savings SHALL preserve input delivery, travel and responsiveness.

#### Scenario: Matched comparisons on Linux and a Windows 10 VM
- **WHEN** baseline and candidate builds replay the same native wheel sequence on each environment
- **THEN** each report identifies the actual renderer and adapter, scale, window size, workload, valid repetitions and process CPU normalized to one logical core
- **AND** the report compares travel, received input, frame intervals and available response percentiles within each matched pair
- **AND** GPU measurements identify their source and scope, with missing counters explicitly marked unavailable

#### Scenario: Distinguishing movement from recovery
- **WHEN** a run includes motion, repeated wheel input toward a blocked edge and a stationary pointer after input stops
- **THEN** the report separates those intervals and excludes interrupted or unmatched runs from comparisons
- **AND** it reports CPU change against the active baseline independently for each primary workload without treating lost input or shorter travel as savings

### Requirement: Correct presentation during localized scrolling
When scrolling changes only part of a view, the desktop SHALL avoid rebuilding unchanged equation imagery solely due to scrolling. Displayed pixels SHALL agree with a full redraw, including overlays and newly exposed areas.

#### Scenario: Scrolling over an unchanged equation
- **WHEN** the user scrolls the palette with a settled equation at constant zoom, scale and theme
- **THEN** scrolling alone causes no fresh equation rasterization or equation texture upload
- **AND** the equation, tile edges, indicators and hover feedback remain visually correct

#### Scenario: Concurrent changes during scrolling
- **WHEN** a popup closes, a caret changes, a background result arrives or the window is exposed, resized or moved between scales during motion
- **THEN** the next displayed result accounts for all changed areas without stale pixels, missing content or obscured controls
- **AND** pending visual updates and input continue without an artificial delay or frame cap

#### Scenario: Display-aware wheel animation
- **WHEN** the native renderer can compute intermediate wheel animation states faster than the current display can present them
- **THEN** it may schedule the same pass's animation follow-up using that display's refresh interval, including time already spent rendering
- **AND** new wheel events, pointer changes, edits, earlier timers and background work can still wake it immediately
- **AND** missing refresh information preserves immediate repaint delivery
