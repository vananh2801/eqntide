# Desktop palette navigation delta

## RENAMED Requirements

- FROM: `### Requirement: Compact math-icon category grid in sidebar`
  TO: `### Requirement: Single-column category navigation in sidebar`

## MODIFIED Requirements

### Requirement: Single-column category navigation in sidebar
The desktop editor sidebar SHALL display 13 palette categories in their existing order in one column of full-width buttons. Each button SHALL show its first assigned Tabler icon and, when labels are enabled, its full category name on a single line. All visible categories SHALL fit without vertical scrolling at the supported minimum window size.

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
- **WHEN** the sidebar renders at any supported DPI
- **THEN** each assigned Tabler icon renders at a uniform `20x20` logical pixels without clipping or distortion
- **AND** every row shows only its first assigned icon, including **Fractions & Radicals** (`math-x-divide-y`), **Accents & Bars** (`overline`), and **Greek Letters** (`alpha`)
- **AND** the icons are left-aligned and all labels share a common left edge, with `12` logical pixels between each icon and its label, matching the icon's left padding

#### Scenario: Compact sidebar balances padding around a single icon
- **WHEN** the user hides sidebar labels
- **THEN** the sidebar is `68` logical pixels wide with `12`-pixel panel margins on each side
- **AND** each category button is `44 x 34` logical pixels with a `20 x 20` icon and `12` logical pixels of padding on each side of the icon
- **AND** the selected category, equation, and active editor focus survive the mode change

### Requirement: Uniform palette tile dimensions and icon scale
Every catalog item button SHALL use uniform `46x32` tiles with `4px` spacing and centered `40x26` Tabler-consistent SVG-derived icons, preserving the specified glyph styles and remaining unclipped at `1058x570` and across DPI changes.

#### Scenario: Catalog icon artwork preserves dimensions and typography
- **WHEN** any catalog entry is rendered in the top three-row palette at minimum window size or after a DPI change
- **THEN** the icon uses Tabler-style geometric strokes, STIX Two Math forms for angle symbols, circular-arc parentheses, and clear arrowheads on single- and double-shaft arrows
- **AND** font-derived artwork uses Nunito Bold outlines for `Functions` and STIX Two Text or STIX Two Math outlines for differentials, `Greek`, and calligraphic, fraktur, and blackboard `Symbols`

#### Scenario: Palette tiles remain uniformly sized and unclipped at minimum width
- **WHEN** any palette category is displayed at `1058x570`
- **THEN** all `46x32` catalog buttons fit within three rows and show centered, unclipped `40x26` icons tinted with the active theme's icon color
- **AND** vertical placement preserves the typographic baselines for `Functions` and positions `\ldots` below the centerline

#### Scenario: Geometric artwork uses consistent strokes and placeholders
- **WHEN** the palette SVGs are generated for structural templates and mathematical symbols
- **THEN** geometric strokes use the main, secondary, or detail width of `1.7`, `1.4`, or `1.15` in the `40x26` viewBox with round caps and joins
- **AND** placeholder boxes use a solid `1.15` stroke, a corner radius of `1.0`, and an opacity of `0.68`
- **AND** placeholders keep their centers when their dimensions snap to the nearest standard size within one viewBox unit on both axes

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

### Requirement: Category icon tooltips and accessibility labels
Each category button in the sidebar SHALL render its first assigned Tabler category icon and expose the category name via hover tooltip and accessible name.

#### Scenario: Hovering over a category icon reveals its category name
- **WHEN** the user hovers the pointer over any category button in the sidebar
- **THEN** a tooltip displays the same human-readable name as the button label

## ADDED Requirements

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

## REMOVED Requirements

### Requirement: Recent category tracking
**Reason**: Recent and its insertion history have been removed.
**Migration**: Legacy `Recent` category preferences fall back to Fractions. Stored history is ignored and omitted from subsequent preference saves.

### Requirement: Three-row palette layout in column order
**Reason**: The layout no longer includes a Recent category or continuous history list.
**Migration**: Use the three-row structured palette layout requirement for the remaining categories.
