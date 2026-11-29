# Spec Delta

## ADDED Requirements

### Requirement: Deduplicated canonical over-accent palette entries
The desktop `Accents & Bars` palette SHALL present one canonical button per over-accent construct—retaining `\widehat{#?}`, `\widetilde{#?}`, `\overrightarrow{#?}`, and `\wideparen{#?}` while removing duplicate `hat` (`\hat{#?}`) and `tilde` (`\tilde{#?}`) entries—while keeping `\hat`, `\tilde`, and `\vec` available in canvas command completion and LaTeX parsing.

#### Scenario: Accents & Bars omits duplicate short hat and tilde tiles
- **WHEN** the user selects the `Accents & Bars` category
- **THEN** the palette displays `\widehat{#?}`, `\widetilde{#?}`, `\overrightarrow{#?}`, and `\wideparen{#?}` without separate `\hat{#?}` or `\tilde{#?}` tiles, and the SVG/atlas check verifies 1-to-1 sync with the updated catalog

#### Scenario: Command completion retains short accent aliases
- **WHEN** the user types `\hat`, `\tilde`, or `\vec` in Equation Canvas command mode
- **THEN** command suggestions still offer them and pressing `Enter` inserts the corresponding accent structure

### Requirement: Palette hover tooltips match canonical exported LaTeX
Hovering over any desktop palette tile SHALL display the canonical LaTeX snippet exported to `LaTeX source` upon clicking that tile (retaining `#?` insertion markers for placeholder slots), except that the `Logic` contradiction tile SHALL retain `\bot`.

#### Scenario: Tooltips reflect canonical exported LaTeX forms
- **WHEN** the user hovers over palette tiles whose internal template uses aliases or environment sugar (including `pmatrix`/`bmatrix`/`vmatrix`/`Vmatrix`, `cases`, `system-brace-*`/`system-bracket-*`, `bra-ket`, `Boxes-box`, `Functions-lim`, stacked `Sums`/`Integrals`/`BigOperators`, labeled `overbrace`/`underbrace`/`overbracket`/`underbracket`, `\degree`, `\prime`/`\dprime`/`\trprime`, and Latin-identical Greek letters)
- **THEN** the hover tooltip displays `\left( \begin{matrix}...\end{matrix} \right)`, `\left[ \begin{matrix}...\end{matrix} \right]`, `\left| \begin{matrix}...\end{matrix} \right|`, `\left\Vert \begin{matrix}...\end{matrix} \right\Vert`, `\left\{ \begin{aligned}...\end{aligned}\right.`, `\left[ \begin{aligned}...\end{aligned}\right.`, `\left\langle #? | #? \right\rangle`, `\boxed{#?}`, `\lim_{#? \rightarrow #?}`, `\sum_{#?} #?`, `\int_{#?} #?`, `\prod_{#?} #?`, `\overset{#?}{\overbrace{#?}}`, `\underset{#?}{\underbrace{#?}}`, `\overset{#?}{\overbracket{#?}}`, `\underset{#?}{\underbracket{#?}}`, `^\circ`, `'`, `''`, `'''`, `o`, and `A`–`Z` matching what clicking inserts into `LaTeX source`

#### Scenario: Contradiction tile retains `\bot` tooltip
- **WHEN** the user hovers over the `Contradiction (bottom)` tile in `Logic`
- **THEN** its tooltip displays `\bot`
