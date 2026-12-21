# Design

## Context

See [proposal.md](./proposal.md) for motivation and capability scope.

Real Windows MathType 7 binary inspection (`Doc1.docx`, `oleObject5.bin`) revealed how MathType itself encodes `\backsim` (`U+223D`):
- OpenType MATH fonts like `Cambria Math` (or encoding `#1 = MTCode`) render as a missing-glyph replacement diamond (`◆?`) inside MathType's GDI engine.
- Native MathType 7 emits `ENCODING_DEF "WinAllCodePages"`, a `FONT_DEF` referencing that encoding, a `FONT_STYLE_DEF` (Plain or Bold), and a **5-byte `CHAR` record** `[0x02, 0x00, typeface, 0x3D, 0x22]` (`opts = 0x00`, NO `OPT_CHAR_ENC_16`).
- `Yu Gothic` (Regular and Bold) is a built-in default Windows system font on Windows 8.1, 10, and 11 across all language editions, natively recognized by MathType with `WinAllCodePages`, and renders `U+223D` with the curled lazy-S textbook shape.
- In Microsoft Word OMML (`<m:oMath>`), `Cambria Math` natively supports `U+223D` (`∽`) and `U+2225` (`∥`) but does not offer a curled lazy-S glyph for `U+223D`, so OMML remains canonical (`Cambria Math`, `U+223D` / `U+223C` / `U+2225`).

Target pipeline:

```text
  LaTeX: \sim (U+223C)   | \backsim (U+223D)                      | \parallel (U+2225)
         |                 |                                        |
         v                 v                                        v
  AST:   <mo>∼</mo>       <mo>∽</mo>                               <mo>∥</mo>
         |                 |                                        |
         +-> OMML: U+223C  +-> OMML: U+223D (Cambria Math)          +-> OMML: U+2225
         +-> MTEF:         +-> MTEF: conditional WinAllCodePages +  +-> MTEF:
             TF_SYMBOL         Textbook: "Yu Gothic" (Bold)             Textbook: "MS Gothic" (Plain)
             0x223C            AMS: "Malgun Gothic" (Plain)             AMS: TF_MTEXTRA
                               5-byte CHAR (opts=0x00, 0x223D)          5-byte CHAR (0x2225)
         +-> Render:       +-> Render:                              +-> Render:
             always STIX       Textbook [DEFAULT]: flipped U+223E       Textbook: STIX U+2AFD
             U+223C            AMS: STIX native U+223D                  AMS:      STIX U+2225
```

## Goals / Non-Goals

**Goals:**
- Provide full, lossless support for `\backsim` (`∽`, `U+223D`) across LaTeX parsing, command completion, `to_latex`, OMML, MathType MTEF, rendering, and the Desktop Palette (`Outline` and `Math` icon styles).
- Rename `SymbolNotation` variants to geographically neutral, accurate names: `Textbook` (default) and `Ams`, with backward-compatible deserialization and CLI aliases for legacy `"vietnamese"` and `"international"` values.
- Make `Textbook` the universal default across Desktop Settings, Palette, Canvas, Pinned previews, `eqntide-bridge` / Toggle TeX, Batch DOCX, and `eqntide-cli`.
- Ensure MathType MTEF files containing `\backsim` open cleanly in Windows MathType using MathType 7's exact 5-byte `opts = 0x00` `WinAllCodePages` record format with `"Yu Gothic"` (Bold), and ensure equations created in MathType with any Plain or Bold font (`Malgun Gothic` Plain, `Yu Gothic`, etc.) decode cleanly back to `\backsim` and render using the user's active `SymbolNotation`.
- Leave `\sim` (`∼`, `U+223C`) invariant in both modes and keep OMML strictly canonical (`Cambria Math`, `U+223D` / `U+223C` / `U+2225`).

**Non-Goals:**
- Altering OMML font or character codes away from canonical `Cambria Math` `U+223D` / `U+2225`.
- Adding new geometry symbols beyond `\backsim`, `\parallel`, and `\triangle`.

## Decisions

### 1. `SymbolNotation::Textbook` (default) and `SymbolNotation::Ams` with legacy aliases

**Decision:**
- Define `SymbolNotation` in `crates/eqntide/src/config/symbol_notation.rs`:
  - `#[default] #[serde(alias = "vietnamese")] Textbook` (serializes as `"textbook"`).
  - `#[serde(alias = "international")] Ams` (serializes as `"ams"`).
- Desktop **Settings** displays `Symbol notation` with `Textbook` and `AMS` choices (`Textbook` default).
- CLI `--symbol-notation` defaults to `textbook` and accepts `textbook` (alias `vietnamese`) and `ams` (alias `international`).
- All `Default` / fallback paths (`eqntide::config::load_active_symbol_notation`, `docx::Options`, `ConvertSnippetRequest`, `ConvertDocumentRequest`, Desktop `Settings`, Toggle TeX via `eqntide-bridge`) resolve to `SymbolNotation::Textbook`.

**Rationale:** Curled lazy-S `\backsim` and slanted `\parallel` are shared across East Asian (Vietnam, China, Japan, Korea) and Russian/European school textbooks, while shallow reversed-tilde `\backsim` and vertical `\parallel` follow AMS-LaTeX. `Textbook` / `AMS` is concise, accurate, and universally understood, while serde/CLI aliases guarantee zero breakage for existing persisted settings or scripts.

### 2. Render-only attribute on `<mo>∽</mo>` + render-private glyph sentinel

**Decision:**
- In `crates/eqntide/src/notation.rs`, define `pub(crate) const TEXTBOOK_BACKSIM_ATTR: &str = "data-eqntide-textbook-backsim";`.
- Under `SymbolNotation::Ams`, return `Cow::Borrowed(math)` with zero allocation for canonical trees, while normalizing legacy non-fence `<mo>⫽</mo>` (`U+2AFD`) back to canonical `<mo>∥</mo>` (`U+2225`) and stripping any `TEXTBOOK_BACKSIM_ATTR` marker so `Textbook -> AMS` batch conversion and rendering always yield canonical AMS glyphs.
- Under `SymbolNotation::Textbook`, mark `<mo>` nodes with trimmed text `"∽"` via `data-eqntide-textbook-backsim="true"` while keeping `node.text == "∽"` (including inside over/under labels and limits such as `\underbrace`, `\xrightarrow`, `\overset`, and `\sum`, since `U+223D` is never a tilde accent); leave `<mo>∼</mo>` and tilde accents untouched; project `<mo>∥</mo>` to `"⫽"` when not a fence delimiter.
- Inside `crates/eqntide/src/render/font.rs`, define `pub(crate) const TEXTBOOK_BACKSIM_GLYPH: char = '\u{E001}';`.
- `render/layout/row.rs` maps `<mo data-eqntide-textbook-backsim="true">∽</mo>` to `TEXTBOOK_BACKSIM_GLYPH` while keeping `Class::Rel` (`5/18 em` TeX spacing) from `'∽'`.
- `render/font/metrics.rs` and `drawing.rs` draw vertically flipped `U+223E` only for `TEXTBOOK_BACKSIM_GLYPH`, letting native `'∽'` (`U+223D`) render via `STIXTwoMath-Regular.ttf`'s native `U+223D` in `Ams` mode.

**Rationale:** Preserves `to_latex()`, `Class::Rel`, `HitRegion.path`, and all public render APIs without leaking PUA code points into `MathNode`, OMML, or MTEF.

### 3. Conditional `WinAllCodePages` `FONT_DEF` (`Yu Gothic` Bold / `Malgun Gothic` Plain / `MS Gothic` Plain) + 5-byte `CHAR` (`opts = 0x00`) in MTEF 5.0

**Decision:**
- Define `pub const TF_BACKSIM: u8 = 250;` (`-6i8 as u8`, biased `0x7A`) and `pub const TF_PARALLEL: u8 = 249;` (`-7i8 as u8`, biased `0x79`) in `crates/eqntide/src/mtef/typeface.rs`.
- Map `'∽'` (`0x223D`) to `(TF_BACKSIM, 0x223D)` and map `'∥'` (`0x2225`) / legacy slanted `'⫽'` (`0x2AFD`) to `(TF_PARALLEL, 0x2225)` in `crates/eqntide/src/mtef/charmap.rs`, while keeping explicit double-bar fences (`fence="true"` / `stretchy="true"`) on `TF_MTEXTRA` in `mtef/encode/tokens.rs`.
- In `crates/eqntide/src/mtef/records.rs`, emit standard 5-byte `CHAR` (`opts = 0x00`) for `TF_BACKSIM` (`[0x02, 0x00, 0x7A, 0x3D, 0x22]`) and `TF_PARALLEL` (`[0x02, 0x00, 0x79, 0x25, 0x22]`) — matching native MathType 7 (`oleObject5.bin`) exactly!
- In `crates/eqntide/src/mtef/mod.rs`, `build_mtef_with_notation(equation_bytes, notation)` and `make_equation_native_with_notation(equation_bytes, notation)` emit only the needed definitions:
  - Under `SymbolNotation::Textbook`:
    - `\backsim` + `\parallel`: `EUCLID_AND_TEXTBOOK_FONT_DEFS` (Encoding `#8 WinAllCodePages`, Font `#4 "Yu Gothic"` Bold `#6`, Font `#5 "MS Gothic"` Plain `#7`).
    - `\backsim` only: `EUCLID_AND_YU_GOTHIC_FONT_DEFS` (`"Yu Gothic"` Bold `#6`).
    - `\parallel` only: `EUCLID_AND_MS_GOTHIC_FONT_DEFS` (`"MS Gothic"` Plain `#7`).
  - Under `SymbolNotation::Ams`:
    - Rewrites `TF_PARALLEL` `0x2225` records to built-in `TF_MTEXTRA` (`0x2225`), emitting zero custom font definitions for `\parallel`.
    - `\backsim`: emits `EUCLID_AND_MALGUN_GOTHIC_FONT_DEFS` (Encoding `#8 WinAllCodePages`, Font `#4 "Malgun Gothic"` Plain `#6` — matching MathType 7's native `\backsim`).
- Propagate `symbol_notation` to `build_mtef_with_notation` / `make_equation_native_with_notation` in `docx/flat_opc/package.rs`, `docx/job/prepare.rs`, `service/snippet.rs`, and `eqntide-bridge`'s `session_routes/update.rs`.
- Keep equations without `U+223D` or `U+2225` (including `\sim`) free of `Yu Gothic` / `MS Gothic` / `Malgun Gothic` / `WinAllCodePages` font definitions.
- Keep the decoder regression test using MathType 7's exact inline `WinAllCodePages` + `Malgun Gothic` Plain (`02 00 7f 3d 22`) MTEF stream to guarantee Plain MathType equations decode to `<mo>∽</mo>` -> `\backsim` and render according to the active `SymbolNotation`.

**Rationale:** `Yu Gothic` (Bold, `0x223D`), `Malgun Gothic` (Plain, `0x223D`), and `MS Gothic` (Plain, `0x2225`) are built-in Windows system fonts carrying canonical Unicode `MTCode` values via `WinAllCodePages` 5-byte `CHAR`, so Windows MathType renders both `\backsim` and `\parallel` matching the active `Textbook` or `AMS` style while decoding losslessly back to canonical `\backsim` and `\parallel`.

### 4. Palette placement and SVG icon generation

**Decision:**
- Keep `backsim` next to `sim` in `"Relations"` (`apps/desktop/src/palette.rs`) with generated AMS `Outline` and `Math` SVGs (`symbol-backsim.svg`, 525 catalog entries).
- Rename `apps/desktop/src/palette/vietnamese_svgs.rs` to `apps/desktop/src/palette/textbook_svgs.rs`, overriding `\backsim` and `\parallel` whenever `SymbolNotation::Textbook` is active (the default).

## Risks / Trade-offs

- **[CLI default behavior change from `ams` to `textbook`]** → Intentional per product requirement ("switch all defaults to the textbook style"). Callers needing AMS previews can pass `--symbol-notation ams` (or legacy `--symbol-notation international`).
- **[Older Windows 7 installations lacking `Yu Gothic`]** → Windows 7 is end-of-life; all supported Windows 8.1/10/11 editions bundle `Yu Gothic` by default, and EqnTide's embedded EMF previews still render identically on every OS.
