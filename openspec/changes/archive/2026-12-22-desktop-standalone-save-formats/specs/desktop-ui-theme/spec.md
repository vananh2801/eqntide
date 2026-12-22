# Spec Delta

## MODIFIED Requirements

### Requirement: Minimum window and Equation canvas layout
The desktop application SHALL launch at its supported minimum inner size. That size SHALL fit the full sidebar, padded three-row palette, fixed-height LaTeX source, and complete single-row editor footer in standalone and Office mode. The Equation canvas SHALL use the remaining space with uniform `8px` vertical gaps to the palette and LaTeX source, and the LaTeX source SHALL have a matching gap to the footer.

#### Scenario: Default launch opens with balanced canvas height
- **WHEN** the desktop application opens with its default viewport configuration
- **THEN** its inner size matches the supported minimum of `1058 x 570` logical pixels, the top palette panel reserves `8px` top and bottom padding around its three-row tile grid, and the LaTeX source panel reserves its fixed `88px` height (`80px` input below an `8px` top gap)
- **AND** the Equation canvas fills the remaining central area with uniform `8px` vertical spacing below the palette divider, above the LaTeX source box, and below the LaTeX source box to the footer divider

#### Scenario: The complete editor footer fits at the minimum size
- **WHEN** the editor is displayed at the supported minimum window size in a standalone or Office session across shipped languages
- **THEN** the target options, numeric controls, pin button, and right-aligned standalone split Save button (`Save PNG` / `Save EMF` / `Save MathML` + format chevron) or Office **Save & Return to Document** button fit on one row without clipping or overlapping

## ADDED Requirements

### Requirement: Standalone Save split button and upward format popup styling
The standalone footer split Save button and its upward format popup SHALL follow the desktop theme's corner-radius tiers, accent feedback, and popup list styling used by Pinned Formulas and Equation canvas LaTeX command completion.

#### Scenario: Split Save button renders unified primary segments with independent hover
- **WHEN** the standalone split Save button renders in Light or Dark mode (including custom background accent themes)
- **THEN** both segments share the `30px` standard button height with `6px` rounded outer corners, square inner meeting edges separated by a `1px` vertical divider, the bundled `chevron-down` icon on the right segment, and independent primary-accent hover/active fill feedback (with both segments adopting disabled styling together when saving is unavailable)

#### Scenario: Format popup matches Pinned Formulas and command completion styling
- **WHEN** the standalone save format popup opens above the split button
- **THEN** it renders in a standard `8px`-rounded themed popup frame positioned `6px` above and right-aligned with the split button
- **AND** each format option row uses `6px` rounded selectable corners, uniform popup row spacing, tinted-accent selection fill (`selected_bg` / `selected_hover_bg` / `selected_fg`) for the active format, and borderless neutral hover feedback (`control_hover_bg`) with a pointing-hand cursor for inactive formats
