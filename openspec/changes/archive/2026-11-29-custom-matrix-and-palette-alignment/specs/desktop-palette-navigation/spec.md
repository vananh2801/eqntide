# Spec Delta

## MODIFIED Requirements

### Requirement: Matrix controls in consolidated matrix category
Selecting the consolidated category that contains matrix templates SHALL expose both the custom matrix dialog button (rendered as a plain `"Custom"` text button without a `dots` icon, with `"Custom matrix"` tooltip/accessibility label) and the contextual matrix row and column adjustment controls inside a trailing tool block at the end of the `MatricesAndBoxes` palette.

#### Scenario: Consolidated matrix category preserves matrix tools
- **WHEN** the user selects the category containing matrix templates
- **THEN** the trailing matrix tool block at the end of the `MatricesAndBoxes` palette includes the `104x32` text-only `Custom` button (without a `dots` icon, with `"Custom matrix"` hover tooltip and accessibility label) above a `2×2` grid of `50x32` `+ row`, `− row`, `+ col`, and `− col` controls aligned row-for-row with the `46x32` palette tiles, without placing a separate matrix action bar above the equation canvas

### Requirement: Three-row palette layout in column order
The palette SHALL reserve the same height for three rows regardless of item count, category, or horizontal overflow. In structured categories, it SHALL organize items into semantic subgroups, fill each subgroup's columns from top to bottom before starting the next column to its right, begin each new subgroup (and any explicit intra-subgroup column run) at the top row of a fresh column leaving unused bottom slots empty, and separate adjacent subgroups with wider horizontal spacing than intra-subgroup columns without vertical divider lines. In `Recent`, items SHALL fill columns continuously without subgroup breaks, and `MatricesAndBoxes` SHALL place a trailing matrix tool block following the last catalog subgroup with the `Custom` button on top and the `2×2` `+ row` / `− row` / `+ col` / `− col` controls below it at equal row heights inside the three-row height.

#### Scenario: Items keep their row and column when the window resizes
- **WHEN** the window is resized while the active category's ordered item list stays the same
- **THEN** each item remains in its assigned subgroup column and row, and resizing changes only the visible portion of the palette without rearranging items

#### Scenario: Subgroups with counts not divisible by three start the next subgroup at row zero
- **WHEN** the user selects a structured category containing subgroups whose item counts are not divisible by three (such as 5-variant operator families in `SumsAndBigOps`, 2-item pairs in `MatricesAndBoxes` and `AccentsAndBars`, or paired 2-row box columns in `MatricesAndBoxes`)
- **THEN** a 2-item subgroup occupies the top two rows with the third row empty, paired 2-row columns inside one subgroup sit in adjacent columns with intra-subgroup spacing (`4px`) and empty third rows, a 5-item subgroup occupies three rows in its first column and the top two rows in its second column, and the following subgroup begins at the top row of the next column separated by a wider horizontal gap (`12px`) without a divider line

#### Scenario: Matrix tool block starts a new column after the last catalog subgroup
- **WHEN** the user selects `MatricesAndBoxes`
- **THEN** the trailing matrix tool block sits after the last `Boxes` subgroup separated by the inter-subgroup gap, with `Custom` (`Custom matrix`) on row 0 (`32px` tall) above a `2×2` grid of `+ row`, `− row` on row 1 (`32px` tall) and `+ col`, `− col` on row 2 (`32px` tall), matching the `32px` height and vertical row positions of all other palette tiles

#### Scenario: Recent starts with the most recently inserted item
- **WHEN** the user opens a populated `Recent` category
- **THEN** the most recently inserted item occupies the top-left slot and older items follow continuously in three-row column order without subgroup breaks
