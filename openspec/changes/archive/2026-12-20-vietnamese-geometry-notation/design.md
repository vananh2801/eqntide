# Design

## Context

See [proposal.md](./proposal.md) for motivation and capability scope.

In EqnTide, all authoring, rendering, and export flows converge on a shared `MathNode` (MathML) tree:

```text
  LaTeX (\sim, \parallel, \triangle)
        |
        v
  Canonical MathNode AST (<mo>~ U+223C</mo>, <mo>|| U+2225</mo>, <mo>tri U+25B3</mo>)
        |
        +---> eqntide::omml::encode (<m:oMath>, canonical U+223C / U+2225 / U+25B3)
        +---> eqntide::mtef::encode (canonical MTEF 5.0: TF_SYMBOL / TF_MTEXTRA)
        +---> [Render-only Projection: apply_symbol_notation(math, notation)]
                |
                +---> eqntide::render (Canvas, Pinned, EMF, PNG, SVG via STIXTwoMath,
                                       including EMF/PNG previews embedded with canonical MTEF)
```

Key codebase constraints:
- `STIXTwoMath-Regular.ttf` renders `U+223D` as a shallow AMS reversed tilde, renders `U+223E` as a deeply curled inverted lazy S (mirroring the Vietnamese SGK lazy S vertically), renders `U+2AFD` cleanly as slanted double slashes, and renders `U+25B3` as an oversized `\bigtriangleup` (`y = [-130, 830]`, `adv = 1172`).
- Every renderer in `crates/eqntide/src/render/` (Canvas alpha masks, Pinned previews, PNG, EMF, SVG) routes glyph metrics and outlines through `Fonts` (`crates/eqntide/src/render/font/drawing.rs` and `metrics.rs`).
- Real Windows MathType testing showed `Times New Roman` (`TF_TEXT`) lacks `U+223D` and `U+2AFD`, and custom MTEF `FONT_DEF` records add unnecessary font-table complexity and cross-machine fragility. Keeping OMML and MTEF strictly canonical (`U+223C` via `TF_SYMBOL`, `U+2225` via `TF_MTEXTRA`) ensures universal compatibility when equations are opened or edited in Word/WPS/MathType while EqnTide's own vector EMF/PNG previews inside MathType OLE / FlatOPC / Batch DOCX display the Vietnamese SGK glyphs.
- `eqntide-bridge` runs stateless conversion endpoints for Office add-ins and already reads shared preferences read-only from `settings.<version>.json` via `eqntide::config::preferences`.
- Desktop Batch DOCX spawns an isolated `--batch-worker` subprocess communicating via `apps/desktop/src/batch/protocol.rs`.

## Goals / Non-Goals

**Goals:**
- Keep LaTeX commands (`\sim`, `\parallel`, `\triangle`), editor AST nodes, OMML exports, MTEF binary streams, and round-trip LaTeX output completely invariant and canonical regardless of the active `SymbolNotation`.
- Guarantee visual consistency across all EqnTide visual outputs (Canvas, Pinned previews, Palette icons, EMF, PNG, SVG, and EMF/PNG previews embedded inside MathType OLE / FlatOPC / Batch DOCX / CLI `--to mathtype`).
- Eliminate the oversized `\triangle` rendering defect across all EqnTide render outputs without affecting OMML/MTEF `U+25B3` encoding.
- Preserve `#![forbid(unsafe_code)]`, zero-warning builds, and full backwards compatibility for existing `eqntide` library and CLI callers.

**Non-Goals:**
- Introducing new LaTeX commands such as `\backsim`, `\sslash`, or `\nparallel`.
- Adding custom MTEF `FONT_DEF` / `FONT_STYLE_DEF` records or altering OMML character codes.
- Changing CLI default output when `--symbol-notation` is omitted.
- Resizing other geometric shapes (`\square`, `\bigcirc`, `\lozenge`, etc.).

## Decisions

### 1. Single pure `MathNode` render-only projection (`apply_symbol_notation`)

**Decision:** Define `SymbolNotation` (`International` default, `Vietnamese`) in `crates/eqntide/src/config/` (re-exported from `eqntide`) and implement a pure helper `apply_symbol_notation(math: &MathNode, notation: SymbolNotation) -> Cow<'_, MathNode>`.
- Under `International`, return `Cow::Borrowed(math)` with zero allocation.
- Under `Vietnamese`, recursively transform only:
  - `<mo>` with trimmed text `"∼"` (`U+223C`) when NOT in an accent slot (child `1` of `<mover>` / `<munder>`, or child `1`/`2` of `<munderover>`).
  - `<mo>` with trimmed text `"∥"` (`U+2225`) when NOT a fence delimiter (`attr("fence") != Some("true")`, `attr("stretchy") != Some("true")`, and not an opening/closing delimiter of a fence `<mrow>` such as `data-omml-d="true"` or paired stretchy delimiters).
- Apply `apply_symbol_notation` exclusively before visual rendering (`render_emf`, `render_emf_with_mtef`, `render_preview`, Canvas, Pinned previews). Never apply it before OMML or MTEF encoding.
- Preserve exact tree structure and child indices so `HitRegion.path` from `render_interactive_alpha_*` maps 1-to-1 back to the editor's canonical `MathNode` tree.

**Rationale:** Placing the projection in one pure function avoids duplicating accent/fence exclusion logic across renderers, keeps OMML/MTEF 100% canonical and portable, and leaves the editor AST and LaTeX source untouched.

**Alternatives considered:**
- *Transform during LaTeX parsing (`parse_latex_to_mathml`)*: Rejected because it leaks display preference into the AST and breaks live toggling in Desktop when an equation is already open on the canvas.
- *Project OMML and MTEF exports too*: Rejected after real Windows MathType testing showed `TF_TEXT` lacks `U+223D`/`U+2AFD` and custom MTEF `Cambria Math` font definitions introduce unnecessary cross-machine complexity. Render-only projection gives exact Vietnamese SGK previews in documents while keeping editable OMML/MTEF streams universally canonical.

### 2. Custom glyph synthesis inside `render/font` for `U+223D` and `U+25B3`

**Decision:** Handle both `U+223D` (`∽`) and `U+25B3` (`△`) centrally in `crates/eqntide/src/render/font/` (`drawing.rs`, `metrics.rs`, `geometry.rs`):
- **`U+223D` (`∽`):** Resolve glyph metrics (`advance_styled`, `ink_styled`, `ink_x_styled`) from `STIXTwoMath`'s `U+223E` glyph ID. When producing `Vec<Seg>` (`glyph_segments_styled`, `draw_styled`), transform each segment's font-space Y coordinate via `y' = y_min + y_max - y` (flipping vertically around the glyph's own vertical center) and reverse contour winding so rasterization (`ab_glyph_rasterizer`), EMF (`WINDING`), and SVG paths all share consistent orientation.
- **`U+25B3` (`△`):** Synthesize a crisp two-contour (6-vertex) equilateral triangle in 1000-upem font space for both `International` and `Vietnamese` modes:
  - Baseline `y_min = 0`, cap height `y_max = 662` (matching `A` at `661` and `Δ` at `662`).
  - Equilateral base width `764` (`x_min = 40`, `x_max = 804`, `advance = 844`), so `764 * sqrt(3) / 2 ≈ 662`.
  - Inner triangle cutout (opposite winding) inset uniformly by `68` font units (matching `STIXTwoMath`'s `fraction_rule_thickness = 0.068 em`): bottom `y = 68`, apex `y = 662 - 136 = 526`, base corners inset horizontally by `68 * sqrt(3) ≈ 118` (`x = 158`, `x = 686`).
  - Provide matching synthetic `advance_styled`, `ink_styled`, `ink_x_styled`, `glyph_segments_styled`, and `draw_styled` results whenever `ch == '\u{25B3}'`.

**Rationale:** Every render target (Canvas, Pinned previews, PNG, EMF, SVG) reads metrics and outlines from `Fonts`. Centralizing both overrides there guarantees pixel-accurate alignment, hit-region parity, and crisp vector EMF/SVG output with zero extra font assets.

**Alternatives considered:**
- *Downscaling `U+25B3` by `0.69x`*: Rejected because stroke thickness shrinks from `67` to `46` font units, making `\triangle` look visibly fainter than adjacent letters.
- *Substituting `U+25B5` (`▵`)*: Rejected because `U+25B5` is only `538` units tall (`y = [28, 566]`), noticeably shorter than capital `A` (`661`) and floating slightly above the baseline.
- *Bundling an additional CJK or custom font for `U+223D`*: Rejected due to binary size bloat and font-license complexity when `STIXTwoMath`'s flipped `U+223E` already matches the Vietnamese SGK shape and stroke weight.

### 3. Canonical OMML and MTEF 5.0 payloads paired with notation-aware EMF previews

**Decision:** Keep OMML and MTEF encoding strictly canonical with zero custom MTEF font definitions:
- `crates/eqntide/src/mtef/` remains unmodified: `∼` (`U+223C`) encodes via `TF_SYMBOL`, and `∥` (`U+2225`) encodes via `TF_MTEXTRA`.
- `crates/eqntide/src/docx/to_omml/` and `ToOmmlOptions` carry no `symbol_notation` field and always emit canonical `U+223C` / `U+2225`.
- `mathml_to_flat_opc_with_notation` (and `mathml_to_flat_opc_with_metrics`) encode canonical `&math` for both OMML (`FlatOpcMode::ModernOmml`) and MTEF (`FlatOpcMode::ModernMathtypeOleEmf`), while rendering the embedded EMF preview from `apply_symbol_notation(math, symbol_notation)` via `render_emf_with_mtef(&display_math, font_pt, Some(&canonical_mtef))`.
- `docx/job/prepare.rs` encodes OLE MTEF and `OmmlFallback` from canonical `&mathml` and renders EMF/PNG previews from `apply_symbol_notation(&mathml, options.symbol_notation)`.
- `service/snippet.rs` and `eqntide-bridge` follow the exact same split: canonical `&math` for `omml`, `flat_opc_omml`, `pptx_omml`, and embedded MTEF; projected `&display_math` for `emf`, `emf_base64`, `png`, `png_base64`, and previews inside `mathtype`, `flat_opc_mathtype`, `picture`, and session updates.

**Rationale:** Pairing canonical MTEF bytes with Vietnamese EMF vector previews gives documents exact Vietnamese textbook appearance in Word/WPS/PowerPoint while remaining 100% compatible when double-clicked into MathType or exchanged internationally.

### 4. TeX relational spacing, OMML tokenization, and lossless LaTeX round-trip

**Decision:**
- Register `∽` (`U+223D`) and `⫽` (`U+2AFD`) in `RELATIONS` in `crates/eqntide/src/symbols/relations.rs` as `Class::Rel`, matching international `∼` and `∥` identically: `5/18 em` TeX relational spacing on both sides in Display and Text contexts, and zero in Script and ScriptScript contexts.
- Use `relations::contains` for OMML `<mo>` tokenization of both characters; no redundant `OMML_OPERATOR_ALIASES` entries are needed.
- Add `"∽" => Some(" \\sim ")` and `"⫽" => Some(" \\parallel ")` in `crates/eqntide/src/mathml_to_latex/symbols.rs`.

**Rationale:** Relational classification preserves identical TeX spacing between Vietnamese and international notation. Registration in `RELATIONS` also preserves `<mo>` tokenization via `relations::contains` when importing legacy OMML containing `A∽B` or `AB⫽CD`, while unconditional reverse mapping guarantees lossless LaTeX round-trip to `\sim` and `\parallel`. The render-only projection and canonical OMML/MTEF exports with zero custom MTEF fonts remain unchanged.

### 5. Propagation across Desktop, Palette, Office Bridge, Batch DOCX, and CLI

**Decision:**
- **Settings schema:** Add `symbol_notation: SymbolNotation` to Desktop `Settings` (`apps/desktop/src/settings/mod.rs` and `schema.rs`), defaulting to `SymbolNotation::International`, with a binary card in `apps/desktop/src/app/settings_ui.rs` (`Symbol notation`: `International` / `Vietnamese`).
- **Desktop live refresh:** Changing `symbol_notation` marks `settings_dirty = true` and invalidates the canvas preview, pinned formula preview cache, and `palette_atlas` / `previous_palette_atlas`.
- **Palette icons:** Provide Vietnamese SVG icon variants for `\sim` and `\parallel` (matching both `IconStyle::Math` and `IconStyle::Outline`) selected by `symbol_notation` when building the palette atlas and shortcut previews.
- **Desktop Insert / Copy / Session:** Forward active `symbol_notation` when rendering previews for Office insertion/updates.
- **Office Bridge (`eqntide-bridge`):** Add `symbol_notation: SymbolNotation` (default `International`) to `eqntide::service::ConvertSnippetRequest` and `ConvertDocumentRequest`, populated read-only via `eqntide::config::load_active_symbol_notation()`.
- **Desktop Batch DOCX:** Add `symbol_notation` to `apps/desktop/src/batch/protocol.rs` and forward it into `ConvertDocumentRequest` -> `docx::Options` (controlling MathType EMF/PNG previews).
- **CLI (`eqntide-cli`):** Add `--symbol-notation <international|vietnamese>` (default `international`) in `apps/cli/src/cli/mod.rs` and forward it only to `docx::Options` in `apps/cli/src/cli/conversion.rs` (not `ToOmmlOptions`) to control rendered MathType EMF/PNG previews (while `--server` mode continues resolving live settings read-only via `eqntide-bridge`).

## Risks / Trade-offs

- **[Re-editing a MathType OLE equation in Word]** -> Because the embedded MTEF payload is canonical (`U+223C`/`U+2225`), opening an equation in MathType itself displays international `∼`/`∥` rather than `∽`/`⫽`, and saving from MathType regenerates its preview. This is an intentional trade-off to eliminate missing-glyph diamonds and custom font definitions in MathType.
- **[Contour winding after vertical flip of `U+223E`]** -> Flipping Y inverts contour orientation; if winding were left inverted, non-zero winding with overlapping contours or GDI `WINDING` could behave unexpectedly. Mitigation: explicitly reverse contour traversal order when flipping `U+223E` and verify non-empty alpha coverage, EMF paths, and SVG paths in unit tests.
- **[Existing tests assuming `U+25B3` raw glyph metrics]** -> Any render test asserting raw `STIXTwoMath` `U+25B3` ascent/descent/width could fail after cap-height normalization. Mitigation: audit render tests and add explicit regression tests verifying `\triangle ABC` baseline alignment (`descent == 0`) and cap-height parity with `A`.
