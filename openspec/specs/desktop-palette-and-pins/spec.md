# desktop-palette-and-pins Specification

## Purpose

Defines desktop formula palette navigation and pinned formula management.

## Requirements

### Requirement: Single-column category navigation in sidebar
The desktop editor sidebar SHALL display 13 palette categories in their existing order in one column of full-width buttons. Each button SHALL show its first assigned category icon in the active `icon_style` (`Math` font SVG by default or `Outline` Tabler icon) and, when labels are enabled, its full category name on a single line. All visible categories SHALL fit without vertical scrolling at the supported minimum window size.

#### Scenario: All categories and navigation buttons fit without vertical scrolling
- **WHEN** the editor is displayed at the supported minimum window size
- **THEN** all 13 category buttons are visible from **Fractions & Radicals** through **Greek Letters**, there is no Recent category, and every label fits without clipping, wrapping, or vertical scrolling
- **AND** the three secondary view buttons are visible in the status bar
- **AND** the category buttons are `34` logical pixels tall with `6` logical pixels between rows with `12` logical pixels of horizontal button padding and `4` logical pixels of vertical button padding
- **AND** the panel uses `12` logical pixels of horizontal margin and `8` logical pixels of vertical margin
- **AND** the `210` logical-pixel sidebar width fits the widest label with approximately `12` logical pixels to the button's right edge

#### Scenario: Selecting a consolidated category displays its mapped items
- **WHEN** the user clicks a category button in the sidebar
- **THEN** that category button becomes selected and the top three-row palette displays the symbols and templates belonging to the catalog groups mapped to that category

#### Scenario: Sidebar category icons share a uniform base typographic scale
- **WHEN** the sidebar renders at any supported DPI under either `Math` or `Outline` icon style
- **THEN** each assigned category icon renders at a uniform `20x20` logical pixels without clipping or distortion
- **AND** every row shows only its first assigned icon, including **Fractions & Radicals** (`math-x-divide-y`), **Accents & Bars** (`overline`), and **Greek Letters** (`alpha`)
- **AND** the icons are left-aligned and all labels share a common left edge, with `12` logical pixels between each icon and its label, matching the icon's left padding

#### Scenario: Compact sidebar balances padding around a single icon
- **WHEN** the user hides sidebar labels
- **THEN** the sidebar is `68` logical pixels wide with `12`-pixel panel margins on each side
- **AND** each category button is `44 x 34` logical pixels with a `20 x 20` icon and `12` logical pixels of padding on each side of the icon
- **AND** the selected category, equation, and active editor focus survive the mode change

### Requirement: Dedicated Functions category and split Arrow categories
The desktop palette SHALL organize mathematical functions into a dedicated `Functions` category (including `\lim`, `\min`, and `\max` templates moved out of `Scripts`) and separate single-glyph arrow symbols (`Arrows`) from placeholder-bearing arrow templates (`LabeledArrows`).

#### Scenario: Functions category contains moved limit/extremum templates and slot-free functions
- **WHEN** the user selects the `Functions` category in the sidebar
- **THEN** the palette displays the placeholder-bearing `\lim`, `\min`, and `\max` templates alongside plain, slot-free named mathematical functions (`sin`, `cos`, `tan`, `log`, `ln`, `exp`, trigonometric, inverse/hyperbolic, and algebraic operators) while `Scripts` no longer lists `\lim`, `\min`, or `\max`

#### Scenario: Plain function buttons allow immediate subsequent script attachment
- **WHEN** the user clicks a slot-free function button such as `sin` or `log` in the `Functions` palette
- **THEN** the upright function token is inserted without wrapping argument placeholders, allowing immediate superscript or subscript attachment such as `\sin^2` or `\log_2`

#### Scenario: Single arrows and labeled arrows appear in separate sidebar categories
- **WHEN** the user switches between the `Arrows` (`arrows-left-right`) and `LabeledArrows` (`arrow-autofit-right`) sidebar tiles
- **THEN** `Arrows` displays only standalone arrow symbol buttons without placeholder boxes, and `LabeledArrows` displays only arrow templates that include top and/or bottom placeholder boxes

### Requirement: Category icon tooltips and accessibility labels
Each category button in the sidebar SHALL render its first assigned category icon for the active `icon_style` and expose the category name as its accessible name in both sidebar modes. Category-name hover tooltips SHALL appear only when the sidebar is collapsed and labels are hidden; expanded sidebar category buttons SHALL NOT show hover tooltips.

#### Scenario: Hovering over a category icon reveals its category name
- **WHEN** the sidebar is collapsed and the user hovers the pointer over any category button
- **THEN** a tooltip displays the same human-readable category name used by the expanded button label

#### Scenario: Hovering over an expanded category button does not show a tooltip
- **WHEN** the sidebar is expanded and the user hovers the pointer over any category button, including its icon or label
- **THEN** no hover tooltip is displayed for that button
- **AND** its category name remains visible beside the icon

#### Scenario: Category accessible names remain available in both modes
- **WHEN** the sidebar is rendered in expanded or collapsed mode
- **THEN** every category button exposes its human-readable category name to assistive technology

#### Scenario: Tooltip behavior follows sidebar mode changes
- **WHEN** the user changes the sidebar between expanded and collapsed mode and then hovers a category button
- **THEN** the button shows a category-name tooltip only in collapsed mode, without requiring an application restart

### Requirement: Matrix controls in consolidated matrix category
Selecting the consolidated category that contains matrix templates SHALL expose both the custom matrix dialog button (rendered as a plain `"Custom"` text button without a `dots` icon, with `"Custom matrix"` tooltip/accessibility label) and the contextual matrix row and column adjustment controls inside a trailing tool block at the end of the `MatricesAndBoxes` palette.

#### Scenario: Consolidated matrix category preserves matrix tools
- **WHEN** the user selects the category containing matrix templates
- **THEN** the trailing matrix tool block at the end of the `MatricesAndBoxes` palette includes the `104x32` text-only `Custom` button (without a `dots` icon, with `"Custom matrix"` hover tooltip and accessibility label) above a `2×2` grid of `50x32` `+ row`, `− row`, `+ col`, and `− col` controls aligned row-for-row with the `46x32` palette tiles, without placing a separate matrix action bar above the equation canvas

### Requirement: Mouse-wheel horizontal scrolling on palette
The top 3-row palette SHALL translate vertical mouse-wheel input into horizontal scrolling whenever the pointer hovers over the palette and the category's items overflow the visible palette width.

#### Scenario: Vertical mouse-wheel scrolls overflowing palette horizontally
- **WHEN** the pointer is over the palette for a category whose 3-row layout exceeds the available palette width and the user scrolls the mouse wheel vertically
- **THEN** the palette pans horizontally while maintaining a maximum of 3 rows and zero vertical scroll offset

#### Scenario: Palette within viewport width ignores wheel overflow scrolling
- **WHEN** all items in the active category fit within the visible palette width and the user scrolls the mouse wheel vertically over the palette
- **THEN** the palette remains at horizontal offset zero and does not scroll vertically

### Requirement: Uniform palette tile dimensions and icon scale
Every catalog item button SHALL use uniform `46x32` tiles with `4px` spacing and centered `40x26` SVG-derived icons matching the active `icon_style` (`Math` using STIX Two Math and Nunito Bold by default, or `Outline` using Tabler-consistent geometric artwork), preserving the specified glyph styles and remaining unclipped at `1058x570` and across DPI changes.

#### Scenario: Catalog icon artwork preserves dimensions and typography
- **WHEN** any catalog entry is rendered in the top three-row palette at minimum window size or after a DPI change
- **THEN** under `Math` style, mathematical symbols, operators, relations, arrows, integrals, big operators, fences, accents, and Greek/script/fraktur/blackboard letters use STIX Two Math outlines, `Functions` labels use Nunito Bold outlines, and empty placeholders use crisp rounded-rect outlines
- **AND** under `Outline` style, icons preserve Tabler-style geometric strokes, STIX Two Math angle forms, circular-arc parentheses, clear arrowheads, Nunito Bold outlines for `Functions`, and STIX outlines for `Greek` and `Symbols`

#### Scenario: Palette tiles remain uniformly sized and unclipped at minimum width
- **WHEN** any palette category is displayed at `1058x570`
- **THEN** all `46x32` catalog buttons fit within three rows and show centered, unclipped `40x26` icons tinted with the active theme's icon color
- **AND** vertical placement preserves the typographic baselines for `Functions` and positions `\ldots` below the centerline

#### Scenario: Geometric artwork uses consistent strokes and placeholders
- **WHEN** palette SVGs are generated for structural templates and mathematical symbols
- **THEN** `Outline` geometric strokes use `1.7`, `1.4`, or `1.15` in the `40x26` viewBox with round caps and joins, and `Math` structural strokes use consistent optical weights paired with STIX Two Math glyph outlines
- **AND** placeholder boxes use a solid subtle stroke (`1.05`–`1.15`), a corner radius of `1.0`, and an opacity of `0.68`
- **AND** placeholders keep their centers when their dimensions snap to standard sizes within one viewBox unit on both axes

#### Scenario: Function names follow baselines suited to their templates
- **WHEN** the `Functions` palette displays plain names and the `\lim`, `\min`, and `\max` templates
- **THEN** plain names share a baseline and the three limit and extremum labels share a higher baseline with their placeholders below

#### Scenario: Multiple integral signs remain distinct
- **WHEN** the `Integrals` palette displays double or triple integral signs in standalone or limit-bearing icons
- **THEN** the spacing between signs accounts for their height so their stems remain distinct inside the icon frame

#### Scenario: Matrix palette buttons render hollow square grids at all catalog dimensions
- **WHEN** the user selects `MatricesAndBoxes`
- **THEN** every matrix grid from `1x2` through `4x4` displays hollow slot boxes
- **AND** matrix grids and the dotted-matrix template preserve their authored cell dimensions and spacing inside the `40x26` frame

### Requirement: Deterministic synchronization between palette catalog and generated SVG icons
Every `ENTRIES` item defined in `crates/eqntide/src/catalog/lookup.rs` SHALL have a corresponding generated `40x26` SVG asset in both `Outline` and `Math` icon sets plus 13 `24x24` `Math` sidebar category SVGs and deterministic embedded source mappings, verified by automated icon checks without requiring a committed PNG sprite atlas or fixed-resolution UV manifest.

#### Scenario: Icon verification detects missing or stale palette SVGs or atlas data
- **WHEN** the icon verification test or script runs after catalog or SVG changes
- **THEN** it verifies a 1-to-1 match between all catalog `ENTRIES` IDs/sources, committed `assets/icons/sources/palette/*.svg` and `assets/icons/sources/palette-math/*.svg` files, the 13 `assets/icons/sources/sidebar-math/*.svg` files, and the desktop's embedded SVG source mappings
- **AND** the asset check verifies SVG frame dimensions, allowed stroke widths, path-based lettering (zero `<text>` nodes), and recorded SVG checksums
- **AND** ordinary desktop compilation requires neither an installed SVG conversion executable nor a committed PNG palette atlas

### Requirement: Horizontal palette navigation without a scrollbar
The palette SHALL use the full viewport width without scrollbars or navigation buttons. Horizontal overflow SHALL support clamped primary-button dragging and vertical mouse-wheel scrolling, with an inset chevron-and-gradient indicator at each clipped edge that blocks underlying tile interaction while preserving scrolling.

#### Scenario: Clipped edges show inset overflow indicators and intercept tile interaction
- **WHEN** palette tiles overflow horizontally and one or both viewport edges clip tiles
- **THEN** The palette SHALL use the full available width for the tile viewport and omit scrollbars and navigation buttons. When its tiles overflow horizontally, it SHALL support primary-button drag and vertical mouse-wheel scrolling sharing a horizontal offset clamped to the scrollable range, and SHALL paint a two-part overflow indicator strictly inside any clipped edge of the tile viewport (`offset > 0` on the left, `offset < max_offset` on the right): a narrow solid `panel_bg` backing strip (`12px`) at the viewport edge holding a crisp directional chevron that blocks pointer hover, tooltips, and tile clicks underneath (while preserving drag and wheel scrolling), adjacent to a `14px` horizontal gradient fading from `panel_bg` into `Color32::TRANSPARENT` inward.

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

### Requirement: Directional contour integral icons match their commands
The Integrals palette SHALL depict the correct loop direction in each standalone and limit-bearing clockwise and anticlockwise contour integral icon. Each tile SHALL insert the template indicated by its icon and label.

#### Scenario: Direction is legible across all six variants
- **WHEN** the Integrals palette displays the standalone, side-lower, and stacked-lower forms of `\varointclockwise` and `\ointctrclockwise`
- **THEN** each clockwise icon shows clockwise travel and each anticlockwise icon shows anticlockwise travel, with the arrowheads discernible from the stems at the displayed `40x26` size
- **AND** activating a tile inserts the corresponding directional operator with the limit placement shown on the tile

### Requirement: Deduplicated canonical over-accent palette entries
The desktop `Accents & Bars` palette SHALL present one canonical button per over-accent construct—retaining `\widehat{#?}`, `\widetilde{#?}`, `\overrightarrow{#?}`, and `\wideparen{#?}` while removing duplicate `hat` (`\hat{#?}`) and `tilde` (`\tilde{#?}`) entries—while keeping `\hat`, `\tilde`, and `\vec` available in canvas command completion and LaTeX parsing.

#### Scenario: Accents & Bars omits duplicate short hat and tilde tiles
- **WHEN** the user selects the `Accents & Bars` category
- **THEN** the palette displays `\widehat{#?}`, `\widetilde{#?}`, `\overrightarrow{#?}`, and `\wideparen{#?}` without separate `\hat{#?}` or `\tilde{#?}` tiles, and the SVG/source-mapping check verifies 1-to-1 sync with the updated catalog

#### Scenario: Command completion retains short accent aliases
- **WHEN** the user types `\hat`, `\tilde`, or `\vec` in Equation canvas command mode
- **THEN** command suggestions still offer them and pressing `Enter` inserts the corresponding accent structure

### Requirement: Palette hover tooltips match canonical exported LaTeX
Hovering over any desktop palette tile SHALL display the canonical LaTeX snippet exported to `LaTeX source` upon clicking that tile (retaining `#?` insertion markers for placeholder slots), except that the `Logic` contradiction tile SHALL retain `\bot`.

#### Scenario: Tooltips reflect canonical exported LaTeX forms
- **WHEN** the user hovers over palette tiles whose internal template uses aliases or environment sugar (including `pmatrix`/`bmatrix`/`vmatrix`/`Vmatrix`, `cases`, `system-brace-*`/`system-bracket-*`, `bra-ket`, `Boxes-box`, `Functions-lim`, stacked `Sums`/`Integrals`/`BigOperators`, labeled `overbrace`/`underbrace`/`overbracket`/`underbracket`, `\degree`, `\prime`/`\dprime`/`\trprime`, and Latin-identical Greek letters)
- **THEN** the hover tooltip displays `\left( \begin{matrix}...\end{matrix} \right)`, `\left[ \begin{matrix}...\end{matrix} \right]`, `\left| \begin{matrix}...\end{matrix} \right|`, `\left\Vert \begin{matrix}...\end{matrix} \right\Vert`, `\left\{ \begin{aligned}...\end{aligned}\right.`, `\left[ \begin{aligned}...\end{aligned}\right.`, `\left\langle #? | #? \right\rangle`, `\boxed{#?}`, `\lim_{#? \rightarrow #?}`, `\sum_{#?} #?`, `\int_{#?} #?`, `\prod_{#?} #?`, `\overset{#?}{\overbrace{#?}}`, `\underset{#?}{\underbrace{#?}}`, `\overset{#?}{\overbracket{#?}}`, `\underset{#?}{\underbracket{#?}}`, `^\circ`, `'`, `''`, `'''`, `o`, and `A`–`Z` matching what clicking inserts into `LaTeX source`

#### Scenario: Contradiction tile retains `\bot` tooltip
- **WHEN** the user hovers over the `Contradiction (bottom)` tile in `Logic`
- **THEN** its tooltip displays `\bot`

### Requirement: Three-row structured palette layout in column order
The palette SHALL keep a constant three-row height, fill structured subgroups in column order with fresh-column boundaries and wider inter-subgroup spacing, and place the matrix tools after the last matrix subgroup.

#### Scenario: Category layout preserves subgroup boundaries and matrix tools
- **WHEN** the palette lays out a structured category or `MatricesAndBoxes`, regardless of item count or horizontal overflow
- **THEN** The palette SHALL reserve the same height for three rows regardless of item count, category, or horizontal overflow. In structured categories, it SHALL organize items into semantic subgroups, fill each subgroup's columns from top to bottom before starting the next column to its right, begin each new subgroup (and any explicit intra-subgroup column run) at the top row of a fresh column leaving unused bottom slots empty, and separate adjacent subgroups with wider horizontal spacing than intra-subgroup columns without vertical divider lines. In `MatricesAndBoxes`, the palette SHALL place a trailing matrix tool block following the last catalog subgroup with the `Custom` button on top and the `2×2` `+ row` / `− row` / `+ col` / `− col` controls below it at equal row heights inside the three-row height.

#### Scenario: Items keep their row and column when the window resizes
- **WHEN** the window is resized while the active category's ordered item list stays the same
- **THEN** each item remains in its assigned subgroup column and row, and resizing changes only the visible portion of the palette without rearranging items

#### Scenario: Subgroups with counts not divisible by three start the next subgroup at row zero
- **WHEN** the user selects a structured category containing subgroups whose item counts are not divisible by three (such as 5-variant operator families in `SumsAndBigOps`, 2-item pairs in `MatricesAndBoxes` and `AccentsAndBars`, or paired 2-row box columns in `MatricesAndBoxes`)
- **THEN** a 2-item subgroup occupies the top two rows with the third row empty, paired 2-row columns inside one subgroup sit in adjacent columns with intra-subgroup spacing (`4px`) and empty third rows, a 5-item subgroup occupies three rows in its first column and the top two rows in its second column, and the following subgroup begins at the top row of the next column separated by a wider horizontal gap (`12px`) without a divider line

#### Scenario: Matrix tool block starts a new column after the last catalog subgroup
- **WHEN** the user selects `MatricesAndBoxes`
- **THEN** the trailing matrix tool block sits after the last `Boxes` subgroup separated by the inter-subgroup gap, with `Custom` (`Custom matrix`) on row 0 (`32px` tall) above a `2×2` grid of `+ row`, `− row` on row 1 (`32px` tall) and `+ col`, `− col` on row 2 (`32px` tall), matching the `32px` height and vertical row positions of all other palette tiles

### Requirement: DPI-aware palette artwork with bounded on-demand rendering
The palette SHALL derive icon pixels from bundled SVGs for the active `icon_style` at the effective display scale, prepare artwork on demand by category, and reuse a bounded working set of category atlases. Switching `icon_style` in Settings SHALL immediately refresh sidebar category buttons, palette tiles, and Settings shortcut previews while releasing obsolete icon resources.

#### Scenario: Startup prepares only the requested category
- **WHEN** the editor first displays a palette category
- **THEN** artwork for that category is prepared using the active `icon_style` without rasterizing all catalog categories
- **AND** icons remain centered inside their existing `40x26` logical frames on `46x32` tiles

#### Scenario: Switching icon style updates sidebar, palette, and shortcut previews immediately
- **WHEN** the user switches `Icon style` between `Math` and `Outline` in **Settings**
- **THEN** sidebar category icons, palette tile atlases, and visible Keyboard Shortcuts preview icons immediately switch to the newly selected style without restarting the application
- **AND** system chrome icons (status navigation, Back, Batch DOCX controls, checkboxes, and folder icons) remain Tabler outline icons

#### Scenario: Fractional-scale palette and shortcut previews avoid resampling
- **WHEN** palette tiles or visible shortcut previews render at a fractional display scale
- **THEN** each image is painted at its rasterized physical dimensions within its unchanged logical layout slot
- **AND** rounding the destination origin does not shrink or stretch the cached image by one pixel

#### Scenario: Warm interaction reuses palette artwork
- **WHEN** the user hovers, scrolls, changes theme, or revisits a still-cached category at the same display scale
- **THEN** no SVG rasterization or replacement atlas pixel upload is caused solely by that interaction
- **AND** color changes reuse the existing monochrome atlas

#### Scenario: Scale transitions preserve palette content and release old resources
- **WHEN** the palette moves between 100%, 125%, 150%, 200%, and 300% display scales
- **THEN** its artwork is regenerated from SVG at the new physical dimensions while category selection, scroll behavior, tooltip text, and insertion actions remain correct
- **AND** obsolete scale resources are released and repeated category cycling stays within the documented cache bound

#### Scenario: Atlas size limits preserve all category artwork
- **WHEN** a category's physical atlas would exceed the active renderer's texture-size limit
- **THEN** its artwork is divided into supported atlas pages without missing, clipped, or substituted catalog icons

### Requirement: Bounded work for wheel input that cannot move the palette
The desktop palette SHALL process wheel input that cannot change its clamped horizontal offset without continuously polling unchanged UI between incoming wheel events. Necessary input delivery and finite visual transitions SHALL remain supported. After input stops, wheel-only processing SHALL settle without requiring pointer movement.

#### Scenario: Continuous wheel input over a fitting category
- **WHEN** all category items fit the viewport and the user repeatedly wheels over a tile or empty palette space
- **THEN** the horizontal offset remains zero with no vertical movement or unintended equation changes
- **AND** the input does not produce a self-sustaining sequence of immediate UI updates solely for the unchanged palette
- **AND** stopping wheel input returns processing to the normal hover state while the pointer remains in place

#### Scenario: Continued outward wheel input at either boundary
- **WHEN** an overflowing palette is at its left or right boundary and the user continues wheeling outward
- **THEN** the offset remains clamped and the unchanged palette does not cause continuous immediate UI updates between wheel events
- **AND** the behavior holds over tiles, empty palette space, and overflow indicators where present

#### Scenario: A moving wheel gesture reaches a boundary
- **WHEN** a wheel gesture moves an overflowing palette and then reaches a boundary
- **THEN** it stops at that boundary without continuing unchanged UI polling solely to exhaust outward wheel motion
- **AND** the final visible tiles and overflow indicators match the clamped position

### Requirement: Responsive palette input after blocked scrolling
After wheel input is blocked by a palette boundary, the palette SHALL respond to input in the opposite direction without waiting for earlier outward motion to decay. Blocked palette wheel input SHALL preserve existing tile actions, drag navigation, tooltips, and input handling outside the palette.

#### Scenario: Reverse direction at a boundary
- **WHEN** the user wheels outward at either boundary and then wheels inward
- **THEN** the next inward wheel input moves the palette away from the boundary without a pause caused by queued outward motion

#### Scenario: Resume normal interaction after blocked wheel input
- **WHEN** the user stops blocked wheel input and then hovers, clicks a tile, drags the palette, or types into the editor
- **THEN** each action retains its established behavior without an accidental tile activation from scrolling
- **AND** hover tooltips resume with their normal timing

#### Scenario: Wheel input moves to another control
- **WHEN** the pointer leaves the palette after blocked scrolling and the user wheels over another scrollable or zoomable control
- **THEN** the target control receives the new input according to its existing wheel and modifier rules

### Requirement: Bounded work during horizontal palette motion
Once a category is ready, scrolling alone SHALL preserve the category layout and artwork. Per-frame tile preparation for display SHALL scale with the visible columns and a bounded margin, independent of the number of distant hidden columns. All tile actions and accessible names SHALL remain available.

#### Scenario: Moving within a large category
- **WHEN** the user repeatedly scrolls Logic, Sets & Symbols in a narrow window with unchanged display scale and icon settings
- **THEN** the current category keeps its layout and artwork without repeated reconstruction or icon uploads
- **AND** diagnostics show that display preparation skips distant hidden columns while both partially visible columns render correctly

#### Scenario: Interaction after columns enter the viewport
- **WHEN** the user wheels or drags a previously hidden column into view and stops
- **THEN** the tile under the pointer has the correct accessible name, tooltip and click action
- **AND** the drag itself activates no tile and the edge indicators continue to block clicks through their solid strips

#### Scenario: Reflow after a change of window or display
- **WHEN** a scrolled palette is resized, moved to another display scale, or switched to a different category or icon style
- **THEN** the palette shows the correct artwork, bounds and indicators for the current view
- **AND** every column remains reachable, including the trailing matrix controls when present

### Requirement: Preserve reusable placeholders
Pinned snapshots SHALL preserve empty structural slots. Picker and drag previews SHALL display their dashed placeholder outlines using canvas styling, with bounds that include empty limits, radicals and matrix cells. Display-only markers SHALL not enter saved math. Inserting a pin into the canvas SHALL focus the first empty slot within the inserted formula and support normal `Ctrl+ArrowRight`/`Ctrl+ArrowLeft` placeholder navigation and a single undo step.

#### Scenario: Preview an incomplete integral template
- **WHEN** a pin contains an integral with empty limits and an empty radical followed by dx
- **THEN** its menu and drag previews show all three empty slots without collapsing their reserved space

#### Scenario: Insert a multi-part template
- **WHEN** the user inserts a pin whose first structure has empty slots but whose final node is ordinary text
- **THEN** focus enters the first inserted slot, ignores pre-existing placeholders elsewhere and `Ctrl+ArrowRight`/`Ctrl+ArrowLeft` navigate normally

#### Scenario: Preserve templates across sessions and undo
- **WHEN** a template pin is saved, reloaded, inserted and undone
- **THEN** its empty structure remains saved unchanged and one undo restores the prior equation and selection

### Requirement: Pin the canvas selection
The desktop SHALL pin only the selected math fragment via the footer pin button, selection context action or fixed Ctrl+D. It SHALL keep up to ten unique snapshots, filling the first empty slot in order 1 through 9 then 0.

#### Scenario: Save a partial expression
- **WHEN** the user selects a fraction within a larger sum and activates the outline pin
- **THEN** only the fraction is saved, the pin becomes filled and the canvas selection stays intact

#### Scenario: Pin a matching selection again
- **WHEN** an identical fragment is selected and the user invokes the filled pin or pin shortcut
- **THEN** the existing pin remains in its current slot without duplication or a removal confirmation

#### Scenario: Full collection
- **WHEN** the user pins a new selection with ten occupied slots
- **THEN** the app displays “All 10 slots are full. Select a formula to replace.”, offers replacement navigation and cancellation, and closes after a successful replacement

### Requirement: Dedicated full-collection replacement mode
While a new pin awaits replacement, the picker SHALL disable Ctrl+M, Delete, Trash and dragging. Trash and grip SHALL be dimmed with no hover background or active cursor. Footer hints SHALL include only selection, Enter replacement and Esc cancellation. Successful replacement SHALL close the picker and restore its invoking editor without inserting a formula. A failed save SHALL retain the picker and pending formula for retry or cancellation.

#### Scenario: Inactive management controls
- **WHEN** the full-collection replacement picker is shown and the user presses Ctrl+M/Delete or clicks or drags its management icons
- **THEN** no move, removal or confirmation starts, and the slots and pending formula remain unchanged

#### Scenario: Replace by mouse or keyboard
- **WHEN** the user selects a target by preview click or Enter
- **THEN** that slot is replaced, the picker closes and the editor selection is preserved

#### Scenario: Storage error during replacement
- **WHEN** saving a chosen replacement fails
- **THEN** the prior slots remain intact and the replacement picker remains available with its pending formula

### Requirement: Render and manage fixed slots
Ordinary navigation SHALL show all ten numbered positions without a title or occupied-count header. Replacement mode SHALL show its dedicated full-collection prompt. Occupied rows SHALL display a rendered preview followed by Trash and then the move handle at the far right. Empty rows SHALL show muted Empty text without either action.

#### Scenario: Browse by mouse
- **WHEN** the user clicks the main pin without a selection
- **THEN** the dropdown opens without changing pins or the canvas

#### Scenario: Remove a pin
- **WHEN** the user clicks Trash or presses Delete on an occupied row during ordinary navigation
- **THEN** removal confirmation opens and only approval clears that position without changing the equation

### Requirement: Command-style adaptive picker
The picker SHALL share the LaTeX command popup selection styling, scrollbar and bottom hints. It SHALL grow horizontally for longer formulas within the viewport. Slot numbers, previews and actions SHALL align vertically. A vertical separator and one 68 DIP wide pin button SHALL follow Zoom. The pin SHALL have standard button height and a centered icon without an arrow button. Footer invocation SHALL align the popup above the button’s right edge.

#### Scenario: Longer formula
- **WHEN** an occupied slot contains a longer expression
- **THEN** the picker expands horizontally up to the viewport boundary before reducing the preview scale

#### Scenario: Consistent footer placement
- **WHEN** the user opens the picker from the footer
- **THEN** the single pin button matches neighboring button heights and the picker appears above its right edge

### Requirement: Anchor the picker to its invoking surface
The footer pin SHALL keep upward `RIGHT_BOTTOM` placement. On the Equation canvas, keyboard invocation (`Ctrl+D` or `\pin`) SHALL clip the caret to `formula-scroll` and anchor below/above at `visible_caret.left()` when `<= 44.0` DIP or beside `visible_caret.right() + 6.0` at `visible_caret.center().y` when taller. In `LaTeX source`, it SHALL anchor above or below the clipped active row. Caret-anchored sessions SHALL lock anchor and side and re-clamp on resize without flipping.

#### Scenario: Canvas keyboard invocation
- **WHEN** the user opens pins through \pin or Ctrl+D on the Equation canvas
- **THEN** the picker opens below/above the canvas-viewport-clipped caret for normal carets (`<= 44.0` DIP) or to the right of `visible_caret.center().y` for tall carets (`> 44.0` DIP), preserving existing insertion and cancellation behavior

#### Scenario: Source keyboard invocation
- **WHEN** the user types \pin or presses Ctrl+D in the lower LaTeX box
- **THEN** the picker opens strictly above or below the full active source row (including wrapped, scrolled, and large-font text) without overlapping the typed line

#### Scenario: Return to the footer pin
- **WHEN** the user closes a keyboard picker and then clicks the footer pin
- **THEN** the picker opens above the pin rather than at the previous caret position

#### Scenario: Removing a wide formula keeps a caret-anchored picker in place
- **WHEN** a caret-anchored pinned-formulas picker is open near the right edge of the window with a wide formula and the user removes that formula through confirmation
- **THEN** the picker remains open at its locked anchor and vertical side instead of shifting horizontally or flipping sides after the slot list narrows

#### Scenario: Viewport resize re-clamps a caret-anchored picker without flipping sides
- **WHEN** a caret-anchored pinned-formulas picker is open and the window narrows or shortens around it
- **THEN** the popup re-clamps to remain inside the viewport while preserving its locked above-or-below side

### Requirement: Reorder without shifting
Outside replacement mode, the desktop SHALL allow handle dragging or keyboard moves to all ten slots. A held drag near or beyond the list's vertical edges SHALL continuously scroll toward hidden slots across the entire window width, including with a stationary pointer. Scrolling SHALL stop on release, cancellation, leaving the active window or returning to the vertical middle. A valid move SHALL keep the menu open, update digit recall and preserve unrelated slots.

#### Scenario: Drag to a hidden slot
- **WHEN** the user drags slot 9 toward the lower list edge while slot 0 is hidden
- **THEN** the list scrolls until slot 0 is visible and releasing over it moves or swaps the formula without inserting it

#### Scenario: Drag upward across the list
- **WHEN** the user holds a dragged formula near the upper list edge
- **THEN** the list scrolls toward earlier positions until the pointer returns to the vertical middle or the list reaches its beginning

#### Scenario: Pointer outside the list within the window
- **WHEN** a held drag moves far above or below the list, including to its left or right, while remaining inside the active app window
- **THEN** scrolling continues in the corresponding vertical direction and returning to a visible row allows the usual move or swap

#### Scenario: Swap
- **WHEN** the user holds the handle of slot 1 and drags over occupied slot 3
- **THEN** the destination highlights and dropping exchanges slots 1 and 3, with only the formula preview following the pointer and no Move or Swap label

#### Scenario: Move into a gap
- **WHEN** the user drags slot 4 over empty slot 0
- **THEN** the destination highlights and dropping fills 0 and clears 4, without a Move or Swap label

#### Scenario: Keyboard equivalent
- **WHEN** the user presses Ctrl+M on an occupied row during ordinary navigation, chooses a destination with arrows and presses Enter
- **THEN** the same move or swap occurs without inserting a formula

#### Scenario: Cancel a move
- **WHEN** the user presses Esc in move mode, drops outside or drops on the source
- **THEN** the positions and canvas remain unchanged

### Requirement: Reuse editable snapshots
During ordinary canvas navigation, choosing an occupied preview by click, Enter or digit recall SHALL insert an independent editable copy at the caret or replace the canvas selection in one undoable operation. It SHALL dismiss the picker and restore canvas focus. Source recall SHALL use source-text substitution instead.

#### Scenario: Reuse after editing the original
- **WHEN** the user edits the original equation and inserts a pinned fraction over a selection
- **THEN** the saved numerator and denominator remain editable and one canvas undo restores the replaced content without modifying the pin

### Requirement: Durable positions
The desktop SHALL persist committed pin changes locally across sessions including all gaps and SHALL report save failures without discarding prior saved positions.

#### Scenario: Restart after a swap and a removal
- **WHEN** the user restarts the desktop app
- **THEN** the same digits recall the swapped formulas and the removed slot remains empty

#### Scenario: One invalid entry
- **WHEN** a saved slot contains malformed math among valid entries
- **THEN** that position appears empty and other valid entries retain their digits

#### Scenario: Unreadable or newer storage
- **WHEN** pin storage is unreadable or uses an unsupported version
- **THEN** the app reports the problem and protects that file from automatic overwrite

#### Scenario: Duplicate saved entries
- **WHEN** the saved collection contains identical formulas in multiple positions
- **THEN** only the earliest valid occurrence is loaded and later positions remain empty

#### Scenario: Concurrent or failed writes
- **WHEN** the saved collection has changed since loading or a write fails
- **THEN** the mutation is rejected with status feedback and the prior in-memory slots remain unchanged

### Requirement: Crisp pinned previews and action icons
The picker SHALL allow taller rows for complex formulas to retain readable fractions and scripts. It SHALL paint formula previews and action icons at their raster dimensions with device-pixel-aligned origins. Trash and grip icons SHALL use 16 DIP artwork with their enabled, hovered or disabled semantic tint.

#### Scenario: Tall formula
- **WHEN** a pinned expression combines fractions and a definite integral
- **THEN** its row grows vertically to preserve readable math instead of imposing a fixed 40 DIP preview height

#### Scenario: Fractional DPI
- **WHEN** the picker is displayed at 100%, 125%, 150%, 175% or 200% DPI
- **THEN** formula previews and action icons paint with one raster pixel per device pixel at aligned origins

### Requirement: Separate row numbers and formula actions
Selection and hover backgrounds SHALL leave the slot number gutter outside. Occupied rows SHALL highlight the formula area and retain padding before the Trash and move actions, including when a scrollbar is visible. Empty rows SHALL extend their hover and selection area through the unused action columns to the row's right edge within the list viewport, without changing popup width or occupied-row action positions.

#### Scenario: Long expression beside actions
- **WHEN** a long formula is displayed in a scrollable picker
- **THEN** its preview remains inside the formula area with visible padding before the action buttons and the slot number stays outside the highlight

#### Scenario: Hover the right side of an Empty row
- **WHEN** the user hovers over the right side of an Empty row where occupied rows display management icons
- **THEN** that area belongs to the same hover surface as the Empty label with no action-sized blank gap
- **AND** the number gutter and scrollbar remain outside the highlight

#### Scenario: Select an Empty row with the keyboard
- **WHEN** arrow navigation highlights an Empty row
- **THEN** the selection background spans from the formula area's left edge through the unused action columns
- **AND** no Trash or move handle appears and occupied rows retain their existing action geometry

### Requirement: Outside-click cancellation
Clicking outside the picker SHALL dismiss navigation, clear pending replacement or movement and cancel command entry without inserting math or changing the canvas selection. Source cancellation SHALL remove only its temporary typed trigger. The footer pin SHALL save a selection or open the menu and SHALL never remove saved formulas.

#### Scenario: Cancel command navigation
- **WHEN** the user opens the picker with `\pin` and clicks the canvas outside it
- **THEN** the picker closes, command entry is cancelled and the previous equation and selection remain intact

#### Scenario: Cancel management
- **WHEN** the user clicks outside during replacement or movement
- **THEN** the menu closes and all pinned slots keep their saved contents

### Requirement: Confirm pinned formula removal
During ordinary navigation, Trash and Delete SHALL request confirmation before removing a formula. The centered modal SHALL use the session-close modal frame, dimming backdrop, centered heading identifying the slot, no subtitle, and standard-height Remove and Cancel buttons. The picker SHALL provide no Undo removal action.

#### Scenario: Approve removal
- **WHEN** the user requests removal and confirms with Remove
- **THEN** only the chosen slot clears and the picker resumes with its other slots intact

#### Scenario: Cancel or click the backdrop
- **WHEN** the confirmation is open
- **THEN** Cancel or Esc closes it without removing the formula, while clicking the dimmed backdrop keeps the confirmation open

#### Scenario: Keyboard control
- **WHEN** confirmation opens
- **THEN** Remove receives initial focus, Tab and arrow keys navigate the buttons, and Enter or Space activates the focused action without routing input to the underlying editor

### Requirement: Stable compact picker rows
The picker SHALL keep its popup width and action columns stable across idle frames, hover and selection changes, including fractional DPI. Each row SHALL allocate its height once, with the same inter-row gap as LaTeX command suggestions and a compact height for empty slots.

#### Scenario: Hover and keyboard selection
- **WHEN** the user hovers over Trash or the move handle and changes the selected row
- **THEN** neither action column shifts horizontally and no extra row spacing is introduced by those controls

### Requirement: Suspend canvas caret activity during pin navigation
While the picker is open, the canvas SHALL hide its caret, suspend blink scheduling and ignore primary and secondary pointer edits. Dismissing the picker with either mouse button SHALL preserve the caret and selection. Cut and Paste SHALL not edit the canvas behind the picker.

#### Scenario: Navigate pinned formulas without canvas blinking
- **WHEN** the user opens the pin picker
- **THEN** no canvas caret or caret underline blinks until navigation ends

#### Scenario: Dismiss using either canvas mouse button
- **WHEN** the user presses and releases the left or right mouse button on the canvas outside the picker
- **THEN** the canvas caret and selection remain unchanged and no canvas context menu opens from that dismissal

### Requirement: Pin the active editor selection
The pin and fixed shortcut SHALL act on the focused editor, including source focus, and share ten slots and duplicate detection. Source selections SHALL be validated independently before saving. Invalid selections SHALL leave slots unchanged and report errors in the bottom status bar. Source actions SHALL ignore stale canvas selections. Without a selection, the picker SHALL insert at the source caret.

#### Scenario: Valid source selection
- **WHEN** the source editor has a valid selected formula and the user clicks the pin or presses Ctrl+D
- **THEN** the selected fragment is pinned without modifying the source, including when surrounding source text is invalid

#### Scenario: Invalid source selection
- **WHEN** the user pins an incomplete selected fragment such as \frac{1}{
- **THEN** no pin is added and the bottom status bar explains the validation error

#### Scenario: Whitespace selection
- **WHEN** the user tries to pin selected source containing only whitespace
- **THEN** no slot changes and the bottom status bar reports that a non-empty formula is required

#### Scenario: Source focus without a selection
- **WHEN** the source box holds focus with a collapsed caret and the user clicks the pin
- **THEN** the picker opens for source insertion and ignores any retained canvas selection

#### Scenario: Full source pin collection
- **WHEN** all slots are occupied and the user pins a new valid source selection
- **THEN** choosing a replacement slot saves the selected formula, closes the picker and preserves the selected source text

### Requirement: Meaningful pin and drag artwork
The footer SHALL use the supplied outline pin icon, switching to the filled pin when the active canvas or source selection matches a saved formula. The reorder handle SHALL use the six-dot vertical grip. All icons SHALL retain 16 DIP artwork and existing hit areas. Enabled row actions SHALL use a readable idle tint, with the grip brightening on hover/drag and Trash turning red on hover. Replacement actions SHALL remain dimmed and inactive.

#### Scenario: Saved selection indicator
- **WHEN** a valid selected fragment on either editor matches a pinned snapshot
- **THEN** the footer displays the filled pin without changing the pin-only button behavior

#### Scenario: Recognizable row actions
- **WHEN** the user views an occupied row during ordinary navigation
- **THEN** Trash appears to the left of the six-dot drag grip, with red Trash hover feedback and a Drag to reorder tooltip on the grip

### Requirement: Follow the image background accent
The enabled outline footer pin SHALL use the active adaptive accent when Image background mode has a loaded image, an accent seed and accent matching enabled. Filled pins SHALL retain the selected accent foreground and disabled pins SHALL remain dimmed. Disabling accent matching or returning to Solid SHALL restore the normal theme icon colors without requiring a restart.

#### Scenario: Toggle adaptive pin color
- **WHEN** the user enables or disables Match accent color to background while using an image
- **THEN** the outline pin switches between the image accent and neutral theme foreground on the next frame in both light and dark modes

#### Scenario: Return to Solid background
- **WHEN** the user switches from an image with adaptive accent to Solid
- **THEN** the footer pin uses the regular theme tint again

### Requirement: Paced held-arrow pinned navigation
Pinned navigation SHALL use the command popup's 350 ms initial hold delay and 100 ms repeat interval: each fresh Up/Down press moves one slot immediately with existing wraparound. This SHALL apply to canvas- and source-origin pickers, replacement and keyboard-move destinations. Native repeat frequency SHALL NOT accelerate navigation. Release, direction change, focus loss, picker closure or a mode transition SHALL reset the hold without catch-up bursts.

#### Scenario: Hold Down in a picker
- **WHEN** the user holds Down in an ordinary, replacement or keyboard-move picker opened from either editor
- **THEN** the first step is immediate, the first repeat waits 350 ms, and later steps occur no faster than once every 100 ms
- **AND** native repeat events do not add extra steps and accepted steps reveal the selected slot

#### Scenario: Cancel a hold across picker modes
- **WHEN** the user releases the direction, changes direction, loses window focus, closes the picker or changes picker mode while holding an arrow
- **THEN** prior repeat timing is cleared and cannot carry into the next mode or opening
- **AND** digit recall, Enter, Esc and removal-confirmation navigation retain their existing behavior

### Requirement: Drag a canvas selection to pin a copy
The desktop SHALL allow a primary-pointer drag beginning within an existing Equation canvas selection to save that fragment by releasing over the enabled footer pin button. Crossing the drag threshold SHALL freeze the selected fragment for the gesture. Saving SHALL copy through the existing pin rules without editing the equation, caret or selection. Ordinary selection drags beginning outside the selection SHALL remain available.

#### Scenario: Save a selected fraction by dragging
- **WHEN** the user drags from inside a selected fraction to the footer pin button and releases there
- **THEN** only that fraction is saved once in the first empty slot in order 1 through 9 then 0
- **AND** the original equation, caret and selection remain intact with no equation undo entry

#### Scenario: Preserve ordinary selection and click behavior
- **WHEN** the user drags from outside the existing selection or clicks without crossing the drag threshold
- **THEN** normal selection or caret placement occurs without saving a pin

#### Scenario: Reuse duplicate and full-collection rules
- **WHEN** the user drops a fragment already pinned or a new fragment while all ten slots are occupied
- **THEN** a duplicate keeps its existing position, while a new fragment opens the footer-anchored replacement picker with the captured fragment pending
- **AND** replacement, cancellation and storage failures follow the existing pin workflow without editing the equation

### Requirement: Transient pin drop guidance
From selection-drag start, the enabled footer pin button SHALL show Batch DOCX-style guidance with accent tint and a dashed outline. While the pointer is over its drop area it SHALL show a stronger fill and solid outline. Feedback SHALL respect theme and display scale, preserve button geometry, and clear on release, Esc, focus loss, window exit or leaving the editor. Only a current valid drop over the enabled button SHALL save.

#### Scenario: Discover the target before hovering
- **WHEN** a selected-fragment drag begins away from the footer pin button
- **THEN** the button immediately displays the dashed guidance state without opening its menu or moving surrounding controls
- **AND** entering the button changes it to the ready state and leaving it restores guidance

#### Scenario: Cancel or release outside the target
- **WHEN** the user presses Esc, leaves the active window, changes tabs or releases outside the button during a fragment drag
- **THEN** feedback and the pending drag are cleared, saved slots and the original selection remain unchanged, and no later frame replays the drop

#### Scenario: Disabled or stale target cannot save
- **WHEN** a modal or disabled editor blocks pinning, or release has no reliable current pointer position
- **THEN** the button does not accept a drop or save a snapshot using stale target coordinates
- **AND** pinned-row reordering and external Batch DOCX file drags do not activate this gesture

### Requirement: Toggle pinned picker from the footer button
While the pinned-formula picker is open without a removal confirmation dialog active, clicking the enabled footer pin button SHALL dismiss the picker instead of keeping it open or repositioning it. Dismissal SHALL preserve saved slots and the active equation, clear any pending replacement, keyboard move, or temporary `\pin` command trigger, prevent the dismissing click from altering canvas selection, and restore focus to the invoking editor surface.

#### Scenario: Clicking the footer pin closes a footer-opened picker
- **WHEN** the user opens the pinned-formula picker by clicking the footer pin button and then clicks the footer pin button again
- **THEN** the picker closes without changing saved slots or the equation
- **AND** focus returns to the active editor surface

#### Scenario: Clicking the footer pin closes a caret-anchored picker
- **WHEN** the pinned-formula picker is open beside the Equation canvas or LaTeX source caret via `Ctrl+D` or typed `\pin` and the user clicks the footer pin button
- **THEN** the picker closes without moving above the footer button, any temporary `\pin` trigger is removed cleanly, and focus returns to the invoking editor

#### Scenario: Clicking the footer pin cancels replacement and keyboard move modes
- **WHEN** the picker is open in full-collection replacement mode or keyboard move mode and the user clicks the footer pin button
- **THEN** the pending replacement or move is cancelled, the picker closes, and saved slots and the equation remain unchanged
