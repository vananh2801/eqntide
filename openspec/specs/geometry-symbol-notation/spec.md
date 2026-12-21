# geometry-symbol-notation Specification

## Purpose

Provides configurable International and Vietnamese **render-only** notation for geometric relations (`\sim` and `\parallel`) while preserving canonical international OMML/MTEF encodings (`U+223C`, `U+2225`) and canonical LaTeX commands across round-trip conversions, and normalizes `\triangle` (`△`) sizing in EqnTide's bundled renderer.

## Requirements

### Requirement: Render-only notation projection keeping OMML, MTEF, and LaTeX canonical
The engine SHALL support first-class `\backsim` (`∽`, `U+223D`) and a render-only `SymbolNotation` mode (`Textbook` default, `Ams` opt-in). Under `Textbook` mode, visual renderers SHALL draw relational `\backsim` with the curled lazy-S glyph and project relational `\parallel` to `⫽` (`U+2AFD`), leaving `\sim` (`U+223C`) unchanged while keeping LaTeX, OMML, and MTEF canonical. Under `Ams` mode, all outputs SHALL use standard AMS / LaTeX glyphs.

#### Scenario: Vietnamese mode renders Vietnamese glyphs in previews while keeping OMML and MTEF canonical
- **WHEN** an equation `\triangle ABC \backsim \triangle A'B'C'`, `AB \parallel CD`, or `x \sim y` is rendered or exported under `Textbook` notation (default, legacy alias `vietnamese`)
- **THEN** the LaTeX source remains `\triangle ABC \backsim \triangle A'B'C'`, `AB \parallel CD`, and `x \sim y`
- **AND** OMML output (`omml`, `flat_opc_omml`, `pptx_omml`, `To OMML` DOCX) contains canonical `Cambria Math` `∽` (`U+223D`), `∥` (`U+2225`), and `∼` (`U+223C`) rather than `⫽`
- **AND** MathType MTEF payloads (`mathtype`, `flat_opc_mathtype`, `picture`, `To Modern MathType` DOCX, and MTEF embedded inside EMF `EMR_COMMENT`) encode canonical `U+223D` for `\backsim`, `U+2225` (`TF_MTEXTRA`) for `\parallel`, and `U+223C` (`TF_SYMBOL`) for `\sim`
- **AND** Canvas, Pinned previews, Palette icons, EMF, PNG, and SVG (including MathType OLE previews and Toggle TeX) render `\backsim` with the curled lazy-S glyph and `\parallel` as `⫽`, while `\sim` renders identically to `Ams` mode

#### Scenario: International mode preserves standard LaTeX glyphs everywhere
- **WHEN** an equation containing `\sim`, `\backsim`, or `\parallel` is rendered or exported under `Ams` notation (legacy alias `international`)
- **THEN** Canvas, Pinned previews, Palette icons, EMF, PNG, SVG, OMML, and MathType MTEF use standard `∼` (`U+223C`), STIX Two Math's native reversed tilde `∽` (`U+223D`), and `∥` (`U+2225`)

### Requirement: Accent and norm-fence exclusions for notation projection
`Textbook` notation projection SHALL NOT transform `\sim` (`U+223C`) or tilde accents (`\widetilde`, `\undertilde`, `\tilde`), SHALL project relational `\backsim` (`<mo>∽</mo>`) consistently even inside over/under labels and limits (`\underbrace`, `\xrightarrow`, `\overset`, `\sum`), and SHALL NOT transform double-bar fence delimiters (`\left\Vert ... \right\Vert`, `<mo stretchy="true">∥</mo>`, or matched norm fences).

#### Scenario: Wide tilde accent is unaffected by Vietnamese mode
- **WHEN** `\widetilde{AB} \backsim \widetilde{CD}`, `\underbrace{x}_{a \backsim b}`, `\xrightarrow{a \backsim b}`, or `x \sim y` is rendered under `Textbook` notation
- **THEN** the over-tilde accents on `AB` and `CD` and relational `\sim` remain unchanged
- **AND** relational `\backsim` receives curled lazy-S rendering in both top-level expressions and over/under labels or limits

#### Scenario: Norm delimiters are unaffected by Vietnamese mode
- **WHEN** `\left\Vert x \right\Vert` or `\begin{Vmatrix} a & b \end{Vmatrix}` is rendered under `Textbook` notation
- **THEN** the vertical double-bar fences remain vertical norm delimiters rather than `U+2AFD`

### Requirement: Curled lazy-S rendering for U+223D in EqnTide renderers
When rendering relational `\backsim` (`∽`, `U+223D`) through EqnTide's bundled STIX Two Math font backend, the renderer SHALL draw the vertically flipped outline of `∾` (`U+223E`) with matching advance width and ink bounds under `Textbook` notation, and SHALL draw `STIXTwoMath-Regular.ttf`'s native `U+223D` reversed tilde glyph under `Ams` notation.

#### Scenario: Canvas, EMF, PNG, and SVG render U+223D as vertically flipped U+223E
- **WHEN** an expression containing `\backsim` (`U+223D`) is laid out and rendered to alpha masks, PNG, EMF, or SVG
- **THEN** under `Textbook` notation its outline segments and raster coverage match the vertically flipped `U+223E` outline from `STIXTwoMath-Regular.ttf`
- **AND** under `Ams` notation its outline segments and raster coverage match the native `U+223D` outline from `STIXTwoMath-Regular.ttf`
- **AND** advance width, ink bounds, and interactive hit regions remain consistent with the drawn glyph in both modes

### Requirement: Canonical MTEF 5.0 encoding without custom font definitions
MTEF 5.0 SHALL encode `\sim` (`0x223C`) via `TF_SYMBOL` with no custom font definitions, `\backsim` (`0x223D`) via `WinAllCodePages` + 5-byte `CHAR` (`Yu Gothic` Bold in `Textbook`, `Malgun Gothic` Plain in `Ams`), and relational `\parallel` (`0x2225`) via `MS Gothic` Plain in `Textbook` or `TF_MTEXTRA` (no custom font defs) in `Ams`.

#### Scenario: MathType MTEF stays canonical while EMF preview reflects Vietnamese notation
- **WHEN** `\triangle ABC \backsim \triangle DEF`, `AB \parallel CD`, and `x \sim y` are packaged to MathType OLE, FlatOPC MathType, or `picture` under `Textbook` or `Ams` notation
- **THEN** equations containing only `\sim` (and `\parallel` under `Ams`) contain no custom `Yu Gothic`, `MS Gothic`, `Malgun Gothic`, or `Cambria Math` font definition and encode `0x223C` (`TF_SYMBOL`) and `0x2225` (`TF_MTEXTRA`)
- **AND** equations containing `\backsim` emit `"WinAllCodePages"` `ENCODING_DEF` + a 5-byte `CHAR` (`opts = 0x00`, `MTCode = 0x223D`) using `"Yu Gothic"` (Bold) under `Textbook` and `"Malgun Gothic"` (Plain) under `Ams`
- **AND** equations containing relational `\parallel` under `Textbook` emit `"WinAllCodePages"` + `"MS Gothic"` (Plain) with canonical `MTCode = 0x2225` (while explicit double-bar fences stay `TF_MTEXTRA`)
- **AND** decoding embedded MTEF—including MathType-authored equations using Plain styles such as `Malgun Gothic` Plain or `MS Gothic` Plain—recovers canonical `<mo>∽</mo>` -> `\backsim`, `<mo>∼</mo>` -> `\sim`, and `<mo>∥</mo>` -> `\parallel` and renders according to the active `SymbolNotation` setting
- **AND** the rendered EMF preview bytes for `\backsim` and `\parallel` differ between `Textbook` and `Ams` modes while `\sim` EMF bytes remain identical

### Requirement: TeX relational spacing, OMML tokenization, and lossless LaTeX round-trip decoding
The pipeline SHALL register `\backsim` (`∽`, `U+223D`) in the canonical command catalog (`Relations`) and keep `∽` (`U+223D`) and `⫽` (`U+2AFD`) in `RELATIONS` as `Class::Rel`, preserving TeX spacing identical to `∼` and `∥`, OMML `<mo>` tokenization via `relations::contains`, and lossless LaTeX round-trip decoding (`∼` -> `\sim`, `∽` -> `\backsim`, `⫽` -> `\parallel`).

#### Scenario: Legacy OMML equations containing Vietnamese symbols decode back to standard LaTeX
- **WHEN** an OMML equation containing `∼` (`U+223C`), `∽` (`U+223D`), or `⫽` (`U+2AFD`) is converted back to LaTeX (such as via Toggle TeX or double-click editing)
- **THEN** `A∼B`, `A∽B`, and `AB⫽CD` tokenize each relation as `<mo>` via `relations::contains`, without redundant `OMML_OPERATOR_ALIASES` entries
- **AND** `∼` decodes to `\sim`, `∽` decodes to `\backsim`, and `⫽` decodes to `\parallel` regardless of the currently active `SymbolNotation` setting

#### Scenario: Vietnamese geometry symbols match international relational spacing
- **WHEN** `a \backsim b`, `a \sim b`, and `a \parallel b` are laid out under `Textbook` or `Ams` notation
- **THEN** `∽` and `⫽` belong to `RELATIONS`, are not binary operators, and both `class_of` and layout node classification return `Class::Rel`
- **AND** each side receives `5/18 em` TeX thick spacing in Display and Text contexts, identical to `∼` and `∥`
- **AND** each side receives zero inter-atom spacing in Script and ScriptScript contexts

### Requirement: Cross-surface propagation of render-only symbol notation
The active `SymbolNotation` setting (default `Textbook`) SHALL propagate to Desktop Canvas, Pinned previews, `\backsim`/`\parallel` Palette icons (`\backsim` in `Relations` with bundled `Outline` and `Math` SVGs), Office bridge / Toggle TeX previews (read-only), Desktop Batch DOCX **To Modern MathType** previews, and `eqntide-cli` `--symbol-notation <textbook|ams>` (default `textbook`), keeping OMML, MTEF, and `\sim` canonical.

#### Scenario: Toggling symbol notation in Settings updates Desktop views immediately
- **WHEN** the user switches `Symbol notation` between `Textbook` and `AMS` in Desktop **Settings**
- **THEN** the Equation Canvas, Pinned formula previews, and `\backsim`/`\parallel` Palette icons immediately re-render using the newly selected notation without restarting
- **AND** the `\sim` Palette icon and rendered `\sim` equations remain unchanged

#### Scenario: Office bridge renders Vietnamese previews read-only while keeping OMML and MTEF canonical
- **WHEN** an Office add-in requests snippet, batch, Toggle TeX, or session conversion (`omml`, `flat_opc_omml`, `mathtype`, `flat_opc_mathtype`, `picture`, `pptx_omml`, `emf`, `png`) with no settings file or `"symbol_notation": "textbook"` (or legacy `"vietnamese"`)
- **THEN** `eqntide-bridge` reads the setting read-only without modifying settings files and defaults to `Textbook` when absent
- **AND** EMF/PNG previews (including MathType OLE previews) reflect `Textbook` notation for `\backsim` and `\parallel` while leaving `\sim` unchanged
- **AND** OMML and MTEF payloads remain canonical (`∽` `U+223D`, `∼` `U+223C`, `∥` `U+2225`)

#### Scenario: Desktop Batch DOCX renders Vietnamese MathType previews while keeping OMML and MTEF canonical
- **WHEN** the user runs Batch DOCX conversion in Desktop with `Textbook` symbol notation active (default)
- **THEN** `To Modern MathType` outputs embed distinct `Textbook` EMF previews for `\backsim` and `\parallel` alongside canonical MTEF payloads
- **AND** `To OMML` outputs contain canonical `∽` (`U+223D`), `∼` (`U+223C`), and `∥` (`U+2225`)

#### Scenario: CLI accepts --symbol-notation with international default for MathType previews
- **WHEN** the user runs `eqntide-cli` on a `.docx` file with `--symbol-notation textbook`, `--symbol-notation ams`, or without `--symbol-notation` for `--to mathtype`
- **THEN** omitting `--symbol-notation` defaults to `textbook` notation (and legacy aliases `vietnamese` / `international` remain accepted)
- **AND** `textbook` embeds distinct textbook EMF/PNG previews for `\backsim` and `\parallel` alongside canonical MTEF (`U+223D` / `U+2225`)
- **AND** `--to omml` / `--to-omml` always emits canonical `Cambria Math` `U+223D` / `U+223C` / `U+2225`

### Requirement: Cap-height baseline-aligned rendering for triangle symbol
In EqnTide's bundled STIX Two Math renderer (Canvas, Pinned previews, EMF, PNG, and SVG), `△` (`U+25B3`, `\triangle`) SHALL render as a cap-height, baseline-aligned equilateral triangle (`y = [0, 662]` in 1000-upem units, uniform stroke width matching STIX Two Math's standard `68/1000 em` rule thickness) under both `International` and `Vietnamese` modes, while OMML and MathType MTEF exports SHALL continue encoding `U+25B3` unchanged.

#### Scenario: Triangle symbol aligns with capital letters in EqnTide previews and EMF
- **WHEN** `\triangle ABC` is rendered to Canvas, Pinned preview, EMF, PNG, or SVG under either `International` or `Vietnamese` mode
- **THEN** `△` sits on the baseline (`descent == 0`) with ascent matching capital `A` rather than extending above cap height or below the baseline
- **AND** OMML and MathType MTEF exports still encode `U+25B3`
