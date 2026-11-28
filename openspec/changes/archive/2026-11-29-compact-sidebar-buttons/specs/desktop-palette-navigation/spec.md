# Spec Delta

## MODIFIED Requirements

### Requirement: Compact math-icon category grid in sidebar
The desktop sidebar SHALL display consolidated symbol and template categories in a 2-column grid of uniformly sized tiles with Tabler category icons so all categories remain visible without vertical scrolling at the minimum supported window size (`1056x560`).

#### Scenario: All categories and navigation buttons fit without vertical scrolling
- **WHEN** the editor view is displayed at the minimum window size of `1056x560`
- **THEN** every category icon button and the bottom `Batch DOCX`, `Settings`, and `About` buttons are visible inside the sidebar without requiring vertical scroll

#### Scenario: Selecting a consolidated category displays its mapped items
- **WHEN** the user clicks a category icon button in the sidebar
- **THEN** that category button becomes selected and the top 3-row palette displays all symbols and templates belonging to the underlying catalog groups mapped to that category

#### Scenario: Sidebar category icons share a uniform base typographic scale
- **WHEN** the sidebar category grid renders across any supported DPI
- **THEN** all 14 category tiles (`Recent` using `history`, `Fractions` using `math-x-divide-y` + `square-root-2`, `Scripts` using `x-power-y`, `Fences` using `parentheses`, `Integrals` using `math-integral`, `SumsAndBigOps` using `sum`, `MatricesAndBoxes` using `matrix`, `AccentsAndBars` using `overline` + `underline`, `Functions` using `math-sin`, `OperatorsAndRelations` using `math-equal-lower`, `Arrows` using `arrows-left-right`, `LabeledArrows` using `arrow-autofit-right`, `LogicSetsSymbols` using `math-avg`, and `Greek` using `alpha` + `omega`) render crisp Tabler icons at a uniform `20x20` size centered inside each `58x34` tile within the `146px` sidebar without clipping or distortion
