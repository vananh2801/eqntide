# Spec Delta

## ADDED Requirements

### Requirement: Canonical over-accent serialization and permissive accent alias input
When serializing MathML over-accents for `^`, `~`, `→`, and `⏜`, `to_latex` SHALL emit `\widehat{...}`, `\widetilde{...}`, `\overrightarrow{...}`, and `\wideparen{...}` respectively, while LaTeX parsing SHALL continue accepting `\hat`, `\tilde`, `\vec`, `\overparen`, and `\overgroup` into the same internal MathML, OMML, and MTEF representations.

#### Scenario: Over-accents serialize to wide and explicit canonical commands
- **WHEN** `to_latex` serializes parsed MathML for over-hat, over-tilde, over-right-arrow, or over-arc accents
- **THEN** it emits `\widehat{...}`, `\widetilde{...}`, `\overrightarrow{...}`, and `\wideparen{...}`

#### Scenario: Short accent aliases parse equivalently and normalize on re-export
- **WHEN** the user enters `\hat{x}`, `\tilde{x}`, `\vec{x}`, or `\overparen{x}`
- **THEN** the parser produces the same MathML AST and visual canvas output as `\widehat{x}`, `\widetilde{x}`, `\overrightarrow{x}`, and `\wideparen{x}`, and re-serializing emits `\widehat{x}`, `\widetilde{x}`, `\overrightarrow{x}`, and `\wideparen{x}`

### Requirement: Extensible arrow alias input normalization
LaTeX parsing SHALL accept `\xrightarrow[below]{above}` and `\xleftarrow[below]{above}` (with optional `[below]` and empty `{above}` combinations) into the same `<mover>`, `<munder>`, and `<munderover>` representations as `\overset` and `\underset` labeled arrows, while `to_latex` continues serializing them canonically as `\overset`/`\underset`.

#### Scenario: Extensible right and left arrows map to canonical overset/underset forms
- **WHEN** `\xrightarrow{a}`, `\xrightarrow[b]{}`, `\xrightarrow[b]{a}`, or the `\xleftarrow` equivalents are parsed
- **THEN** the parser emits the same MathML AST as `\overset{a}{\rightarrow}`, `\underset{b}{\rightarrow}`, and `\overset{a}{\underset{b}{\rightarrow}}` (and `\leftarrow` counterparts) and re-serializes to the canonical `\overset`/`\underset` forms

### Requirement: Delimited double-bar matrix serialization
When parsing `\begin{Vmatrix}...\end{Vmatrix}`, the parser SHALL attach prefix and postfix attributes to its stretchy `‖` delimiters so `to_latex` emits `\left\Vert \begin{matrix}...\end{matrix} \right\Vert` and preserves stretchy fence semantics across LaTeX roundtrips.

#### Scenario: Double-bar matrix roundtrips with stretchy fences
- **WHEN** `\begin{Vmatrix} a & b \\ c & d \end{Vmatrix}` is parsed to MathML and serialized via `to_latex`
- **THEN** `to_latex` emits `\left\Vert \begin{matrix} a & b \\ c & d \end{matrix} \right\Vert` and re-parsing preserves `stretchy="true"` on both `‖` fence operators

### Requirement: Left-aligned `aligned` serialization for systems and cases
When parsing `\begin{cases}...\end{cases}` or `\begin{aligned}...\end{aligned}`, the parser SHALL produce an `<mtable>` with `columnalign="left"` (wrapped in `{` and empty right delimiters for `cases`). `to_latex` SHALL serialize all-left-aligned `<mtable>` elements as `\begin{aligned}...\end{aligned}` while preserving `\begin{array}{...}` for non-all-left tables and keeping left alignment across OMML, MTEF, and rendering.

#### Scenario: Multi-column cases serializes as aligned
- **WHEN** `\begin{cases} a & b \\ c & d \end{cases}` is parsed to MathML and serialized via `to_latex`
- **THEN** the `<mtable>` has `columnalign="left"` and `to_latex` emits `\left\{ \begin{aligned} a & b \\ c & d \end{aligned}\right.`

#### Scenario: Single-column systems serialize as aligned
- **WHEN** `\left\{ \begin{array}{l} x \\ y \end{array} \right.` or `\left[ \begin{aligned} x = 1 \\ y = 2 \end{aligned}\right.` is parsed to MathML and serialized via `to_latex`
- **THEN** `to_latex` emits `\left\{ \begin{aligned} x \\ y \end{aligned}\right.` and `\left[ \begin{aligned} x=1 \\ y=2 \end{aligned}\right.` respectively

#### Scenario: Mixed-alignment arrays remain array environments
- **WHEN** `\begin{array}{lcr} a & b & c \end{array}` is parsed to MathML and serialized via `to_latex`
- **THEN** `to_latex` continues emitting `\begin{array}{lcr} a & b & c \end{array}`

### Requirement: Prime preservation inside prescript arguments
When serializing `<mmultiscripts>` prescript children that contain `′` (`U+2032`), `to_latex` SHALL emit `\prime` rather than `'`, while continuing to emit `'`, `''`, and `'''` for right-hand prime scripts.

#### Scenario: Left prime preserves `\prime` through roundtrip
- **WHEN** `\prescript{\prime}{}{x}` is parsed and serialized via `to_latex`
- **THEN** `to_latex` emits `\prescript{\prime}{}{x}` and re-parsing preserves `<mo>′</mo>` inside the prescript slot while `f'` continues serializing as `f'`
