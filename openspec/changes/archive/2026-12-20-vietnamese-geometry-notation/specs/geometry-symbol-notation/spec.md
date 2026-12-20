# geometry-symbol-notation Specification

## Purpose

Provides configurable International and Vietnamese **render-only** notation for geometric relations (`\sim` and `\parallel`) while preserving canonical international OMML/MTEF encodings (`U+223C`, `U+2225`) and canonical LaTeX commands across round-trip conversions, and normalizes `\triangle` (`△`) sizing in EqnTide's bundled renderer.

## ADDED Requirements

### Requirement: Render-only notation projection keeping OMML, MTEF, and LaTeX canonical
The engine SHALL support a render-only `SymbolNotation` mode (`International` default, `Vietnamese` opt-in). Under `Vietnamese` mode, visual renderers SHALL project relational `<mo>∼</mo>` to `∽` (`U+223D`) and relational `<mo>∥</mo>` to `⫽` (`U+2AFD`), while LaTeX, MathML AST, OMML, and MTEF payloads remain canonical (`U+223C`, `U+2225`). Under `International` mode, all outputs SHALL use `U+223C` and `U+2225`.

#### Scenario: Vietnamese mode renders Vietnamese glyphs in previews while keeping OMML and MTEF canonical
- **WHEN** an equation `\triangle ABC \sim \triangle A'B'C'` or `AB \parallel CD` is rendered or exported under `Vietnamese` notation
- **THEN** the LaTeX source remains `\triangle ABC \sim \triangle A'B'C'` / `AB \parallel CD`
- **AND** OMML output (`omml`, `flat_opc_omml`, `pptx_omml`, `To OMML` DOCX) contains canonical `∼` (`U+223C`) and `∥` (`U+2225`) rather than `∽` or `⫽`
- **AND** MathType MTEF payloads (`mathtype`, `flat_opc_mathtype`, `picture`, `To Modern MathType` DOCX, and MTEF embedded inside EMF `EMR_COMMENT`) encode canonical `U+223C` (`TF_SYMBOL`) and `U+2225` (`TF_MTEXTRA`) with zero custom font definitions
- **AND** Canvas, Pinned previews, Palette icons, EMF, PNG, and SVG (including MathType OLE previews) render the Vietnamese glyphs `∽` and `⫽`

#### Scenario: International mode preserves standard LaTeX glyphs everywhere
- **WHEN** an equation containing `\sim` or `\parallel` is rendered or exported under `International` notation
- **THEN** Canvas, Pinned previews, Palette icons, EMF, PNG, SVG, OMML, and MathType MTEF continue using `∼` (`U+223C`) and `∥` (`U+2225`)

### Requirement: Accent and norm-fence exclusions for notation projection
Vietnamese notation projection SHALL NOT transform tilde accents (`\widetilde`, `\undertilde`, or accent children of `<mover>`, `<munder>`, `<munderover>`) and SHALL NOT transform double-bar fence delimiters (`\left\Vert ... \right\Vert`, `<mo stretchy="true">∥</mo>`, or matched norm fences).

#### Scenario: Wide tilde accent is unaffected by Vietnamese mode
- **WHEN** `\widetilde{AB} \sim \widetilde{CD}` is rendered under `Vietnamese` notation
- **THEN** the over-tilde accents on `AB` and `CD` remain tilde accents rather than `U+223D`
- **AND** only the binary relation `\sim` is projected to `U+223D` for rendering

#### Scenario: Norm delimiters are unaffected by Vietnamese mode
- **WHEN** `\left\Vert x \right\Vert` or `\begin{Vmatrix} a & b \end{Vmatrix}` is rendered under `Vietnamese` notation
- **THEN** the vertical double-bar fences remain vertical norm delimiters rather than `U+2AFD`

### Requirement: Curled lazy-S rendering for U+223D in EqnTide renderers
When rendering `∽` (`U+223D`) through EqnTide's bundled STIX Two Math font backend (Equation Canvas, Pinned previews, EMF, PNG, and SVG), the renderer SHALL draw the glyph outline of `∾` (`U+223E`) flipped vertically around its vertical center with matching advance width and ink bounds, producing the Vietnamese textbook curled horizontal S orientation (diagonal rising from bottom-left to top-right).

#### Scenario: Canvas, EMF, PNG, and SVG render U+223D as vertically flipped U+223E
- **WHEN** an expression containing `U+223D` (`∽`) is laid out and rendered to alpha masks, PNG, EMF, or SVG
- **THEN** its outline segments and raster coverage match the vertically flipped `U+223E` outline from `STIXTwoMath-Regular.ttf`
- **AND** advance width, ink bounds, and interactive hit regions remain consistent with the drawn glyph

### Requirement: Canonical MTEF 5.0 encoding without custom font definitions
When encoding `\sim` and `\parallel` to MathType MTEF 5.0 under either `SymbolNotation`, the encoder SHALL emit standard canonical records (`∼` `U+223C` via `TF_SYMBOL`, `∥` `U+2225` via `TF_MTEXTRA`) with no custom `Cambria Math` `FONT_DEF` or `FONT_STYLE_DEF` records. When embedding an EMF preview inside MathType OLE or FlatOPC packages, `render_emf_with_mtef` SHALL draw the projected display math (`SymbolNotation::Vietnamese` when enabled) while embedding the canonical MTEF byte stream.

#### Scenario: MathType MTEF stays canonical while EMF preview reflects Vietnamese notation
- **WHEN** `\triangle ABC \sim \triangle DEF` and `AB \parallel CD` are packaged to MathType OLE, FlatOPC MathType, or `picture` under `Vietnamese` notation
- **THEN** the MTEF stream contains no `Cambria Math` font definition and encodes `0x223C` (`TF_SYMBOL`) and `0x2225` (`TF_MTEXTRA`)
- **AND** decoding the embedded MTEF recovers canonical `<mo>∼</mo>` / `<mo>∥</mo>` -> `\sim` / `\parallel`
- **AND** the rendered EMF preview bytes differ from `International` mode

### Requirement: TeX relational spacing, OMML tokenization, and lossless LaTeX round-trip decoding
The pipeline SHALL register `∽` (`U+223D`) and `⫽` (`U+2AFD`) in `RELATIONS` as `Class::Rel`, preserving TeX spacing identical to `∼` and `∥`, OMML `<mo>` tokenization via `relations::contains`, and lossless LaTeX round-trip decoding. Notation projection SHALL remain render-only, with canonical OMML/MTEF and zero custom MTEF fonts.

#### Scenario: Legacy OMML equations containing Vietnamese symbols decode back to standard LaTeX
- **WHEN** an OMML equation containing `∽` (`U+223D`) or `⫽` (`U+2AFD`) is converted back to LaTeX (such as via Toggle TeX or double-click editing)
- **THEN** legacy `A∽B` and `AB⫽CD` tokenize each relation as `<mo>` via `relations::contains`, without redundant `OMML_OPERATOR_ALIASES` entries
- **AND** `∽` decodes to `\sim` and `⫽` decodes to `\parallel` regardless of the currently active `SymbolNotation` setting

#### Scenario: Vietnamese geometry symbols match international relational spacing
- **WHEN** `a \sim b` and `a \parallel b` are laid out under `Vietnamese` notation
- **THEN** `∽` and `⫽` belong to `RELATIONS`, are not binary operators, and both `class_of` and layout node classification return `Class::Rel`
- **AND** each side receives `5/18 em` TeX thick spacing in Display and Text contexts, identical to international `∼` and `∥`
- **AND** each side receives zero inter-atom spacing in Script and ScriptScript contexts

### Requirement: Cross-surface propagation of render-only symbol notation
The active `SymbolNotation` setting SHALL propagate to Desktop Canvas rendering, Pinned previews, `\sim`/`\parallel` Palette icons, Office bridge previews (`eqntide-bridge`, reading active settings read-only), and Desktop Batch DOCX **To Modern MathType** previews. All OMML and MTEF payloads SHALL remain canonical (`U+223C` / `U+2225`). `eqntide-cli` SHALL expose `--symbol-notation <international|vietnamese>` (default `international`) for MathType EMF/PNG previews.

#### Scenario: Toggling symbol notation in Settings updates Desktop views immediately
- **WHEN** the user switches `Symbol notation` between `International` and `Vietnamese` in Desktop **Settings**
- **THEN** the Equation Canvas, Pinned formula previews, and `\sim`/`\parallel` Palette icons immediately re-render using the newly selected notation without restarting

#### Scenario: Office bridge renders Vietnamese previews read-only while keeping OMML and MTEF canonical
- **WHEN** an Office add-in requests snippet, batch, or session conversion (`omml`, `flat_opc_omml`, `mathtype`, `flat_opc_mathtype`, `picture`, `pptx_omml`, `emf`, `png`) while `settings.<version>.json` sets `"symbol_notation": "vietnamese"`
- **THEN** `eqntide-bridge` reads the setting read-only without modifying settings files
- **AND** EMF/PNG previews (including MathType OLE previews) reflect `Vietnamese` notation
- **AND** OMML and MTEF payloads remain canonical (`∼` `U+223C` / `∥` `U+2225`)

#### Scenario: Desktop Batch DOCX renders Vietnamese MathType previews while keeping OMML and MTEF canonical
- **WHEN** the user runs Batch DOCX conversion in Desktop with `Vietnamese` symbol notation enabled
- **THEN** `To Modern MathType` outputs embed distinct Vietnamese EMF previews alongside canonical MTEF payloads
- **AND** `To OMML` outputs contain canonical `∼` (`U+223C`) and `∥` (`U+2225`)

#### Scenario: CLI accepts --symbol-notation with international default for MathType previews
- **WHEN** the user runs `eqntide-cli` on a `.docx` file with `--symbol-notation vietnamese` for `--to mathtype`
- **THEN** the output embeds a distinct Vietnamese EMF/PNG preview alongside canonical MTEF (`U+223C` / `U+2225`)
- **AND** `--to omml` / `--to-omml` always emits canonical `U+223C` / `U+2225`
- **AND** omitting `--symbol-notation` defaults to `international` notation

### Requirement: Cap-height baseline-aligned rendering for triangle symbol
In EqnTide's bundled STIX Two Math renderer (Canvas, Pinned previews, EMF, PNG, and SVG), `△` (`U+25B3`, `\triangle`) SHALL render as a cap-height, baseline-aligned equilateral triangle (`y = [0, 662]` in 1000-upem units, uniform stroke width matching STIX Two Math's standard `68/1000 em` rule thickness) under both `International` and `Vietnamese` modes, while OMML and MathType MTEF exports SHALL continue encoding `U+25B3` unchanged.

#### Scenario: Triangle symbol aligns with capital letters in EqnTide previews and EMF
- **WHEN** `\triangle ABC` is rendered to Canvas, Pinned preview, EMF, PNG, or SVG under either `International` or `Vietnamese` mode
- **THEN** `△` sits on the baseline (`descent == 0`) with ascent matching capital `A` rather than extending above cap height or below the baseline
- **AND** OMML and MathType MTEF exports still encode `U+25B3`
