# Proposal

## Why

Vietnamese mathematics textbooks (SGK) write triangle similarity as a curled horizontal "lazy S" (`∽`, `U+223D`) and parallelism as slanted double slashes (`⫽`, `U+2AFD`), whereas international LaTeX renders `\sim` (`∼`, `U+223C`) and `\parallel` (`∥`, `U+2225`). Additionally, `STIXTwoMath-Regular.ttf` draws `\triangle` (`△`, `U+25B3`) as a large operator (`960` font units tall, dropping `-130` below the baseline) instead of cap-height, making `\triangle ABC` look oversized in EqnTide previews and EMF exports. Adding a render-only notation setting and fixing `\triangle` sizing lets users keep standard LaTeX commands (`\sim`, `\parallel`, `\triangle`) and canonical international OMML/MTEF binary payloads while getting Vietnamese SGK visuals across EqnTide's Canvas, Pinned previews, Palette icons, EMF, PNG, SVG, and MathType OLE previews.

## What Changes

- Add a persisted `symbol_notation` preference (`international` default, `vietnamese` opt-in) in `settings.<version>.json` with a binary selector card in the desktop **Settings** tab and read-only preference loading in `eqntide::config` for `eqntide-bridge`.
- Introduce a **render-only** projection (`apply_symbol_notation`) for `SymbolNotation::Vietnamese` while keeping canonical LaTeX (`\sim`, `\parallel`), MathML AST semantics, **OMML**, and **MathType MTEF** unchanged (`∼` `U+223C` and `∥` `U+2225`):
  - `\sim` (`<mo>∼</mo>`, excluding over/under accents like `\widetilde`) renders as `U+223D` (`∽`) across Canvas, Pinned previews, Palette icons, EMF, PNG, and SVG (including EMF/PNG previews embedded inside MathType OLE / FlatOPC / Batch DOCX / CLI `--to mathtype`).
  - `\parallel` (`<mo>∥</mo>`, excluding stretchy/norm fences like `\left\Vert ... \right\Vert`) renders as `U+2AFD` (`⫽`) across Canvas, Pinned previews, Palette icons, EMF, PNG, and SVG (including MathType OLE previews).
  - OMML (`omml`, `flat_opc_omml`, `pptx_omml`, `To OMML` DOCX) and MTEF (`mathtype`, `flat_opc_mathtype`, `picture`, `To Modern MathType` DOCX) **always** emit canonical `U+223C` (`∼`) and `U+2225` (`∥`) with zero custom MTEF font definitions (`∼` -> `TF_SYMBOL 0x223C`, `∥` -> `TF_MTEXTRA 0x2225`), avoiding missing-glyph diamonds and custom font incompatibilities in external Word/MathType installations.
  - Propagate `symbol_notation` across Desktop rendering, Desktop Palette icons (`\sim`, `\parallel`), Office Add-in preview rendering (`eqntide-bridge`), Desktop Batch DOCX MathType previews, and `eqntide-cli` via `--symbol-notation <international|vietnamese>` (defaulting to `international`) for rendered MathType EMF/PNG previews.
- Render `U+223D` (`∽`) in EqnTide's bundled `STIXTwoMath` font backend by vertically flipping `U+223E` (`∾`) around its center axis so Canvas, Pinned previews, EMF, PNG, and SVG match the curled Vietnamese SGK lazy-S shape.
- Register `∽` (`U+223D`) and `⫽` (`U+2AFD`) in `RELATIONS` as `Class::Rel`, giving both sides `5/18 em` TeX relational spacing identical to `∼` and `∥` in Display and Text contexts (zero in script contexts). OMML decoding tokenizes legacy `A∽B` and `AB⫽CD` as `<mo>` via `relations::contains`, and `mathml_to_latex` decodes `U+223D` -> `\sim` and `U+2AFD` -> `\parallel` for standard LaTeX round-trips.
- Normalize `\triangle` (`△`, `U+25B3`) rendering in EqnTide's `STIXTwoMath` font backend (for both International and Vietnamese modes) to a cap-height (`y = [0, 662]`), baseline-aligned equilateral triangle using STIX Two Math's standard stroke thickness (`68/1000 em`), leaving OMML and MTEF `U+25B3` encoding unchanged.

## Capabilities

### New Capabilities
- `geometry-symbol-notation`: Configurable International vs. Vietnamese render-only projection for geometry relations (`\sim`, `\parallel`), STIX lazy-S (`U+223D`) and cap-height triangle (`U+25B3`) glyph rendering, canonical international OMML/MTEF preservation (zero custom MTEF fonts), `Class::Rel` spacing (`5/18 em` on both sides in Display/Text, zero in scripts) with OMML `<mo>` tokenization via `relations::contains`, lossless round-trip LaTeX decoding, and consistent propagation across Desktop, Palette icons, Office bridge, Batch DOCX, and CLI MathType previews.

### Modified Capabilities
- `desktop-settings-persistence`: Add the persisted `symbol_notation` preference (`international` / `vietnamese`) with Settings UI control, per-field validation/migration/reconciliation, and read-only bridge preference discovery.

## Impact

- **`crates/eqntide`**: `config/preferences.rs`, `notation.rs`, `symbols/relations.rs` (`RELATIONS`), `mathml_to_latex/symbols.rs`, `render/font/` (`drawing.rs`, `metrics.rs`, `geometry.rs`), `docx/options.rs`, `docx/job/prepare.rs`, `docx/flat_opc/`, and `service/` (`contracts.rs`, `document.rs`, `snippet.rs`). MTEF encoders (`crates/eqntide/src/mtef/`) and `docx/to_omml/` stay strictly canonical with zero custom font definitions.
- **`crates/eqntide-bridge`**: Read active `symbol_notation` from `eqntide::config` when rendering EMF/PNG previews for `/convert/snippet`, `/convert/snippets`, and session updates while keeping OMML/MTEF canonical.
- **`apps/desktop`**: `settings/` (`mod.rs`, `schema.rs`), `app/settings_ui.rs`, `app/events.rs`, `app/session.rs`, `app/pins/`, `palette.rs` / palette SVG artwork for `\sim` and `\parallel`, and `batch/` worker protocol to forward `symbol_notation` into MathType preview rendering.
- **`apps/cli`**: Add `--symbol-notation <international|vietnamese>` (`default = international`) in `apps/cli/src/cli/mod.rs` and forward it to `docx::Options` (not `ToOmmlOptions`) in `apps/cli/src/cli/conversion.rs` so it controls rendered MathType EMF/PNG previews (keeping `--server` mode reading `settings.<version>.json` via `eqntide-bridge`).
