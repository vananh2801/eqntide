# Spec Delta

## ADDED Requirements

### Requirement: Legible vector, arrow, dot, tilde, bar and nested accents
EqnTide SHALL render single, wide, scripted, and nested over-accents—including vector arrows, bidirectional arrows, time-derivative dots, tildes, overbars, and stacked marks—with clear separation from their bases, balanced centering over italic and multi-character content, and preserved editable structure across OMML and MathType conversions.

#### Scenario: Single, wide, and nested accents clear their bases
- **WHEN** the user renders `\vec{F}`, `\vec{v}`, `\vec{\omega}`, `\overrightarrow{AB}`, `\overleftrightarrow{AB}`, `\dot{x}`, `\ddot{x}`, `\ddot{\theta}`, `\tilde{x}`, `\widetilde{ABC}`, `\bar{x}`, `\overline{AB}`, and `\dot{\vec{r}}`
- **THEN** compact marks stay centered above single glyphs, wide marks span their full multi-character base, and stacked marks in `\dot{\vec{r}}` remain vertically separated and aligned above `r` while preserving P4 hat geometry

#### Scenario: Accented bases with scripts avoid collisions and survive roundtrips
- **WHEN** expressions such as `\vec{F}_{12}`, `\hat{x}^2`, and `\dot{\vec{r}}` are rendered and converted across LaTeX, OMML, MathType OLE, and EMF (including source-free recovery)
- **THEN** attached subscripts and superscripts do not collide with the accent or base glyph
- **AND** every converted form preserves its editable accent and script structure
