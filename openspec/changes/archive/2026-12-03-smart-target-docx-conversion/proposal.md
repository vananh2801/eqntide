# Proposal

## Why

Batch DOCX conversion in `eqntide-desktop` and `eqntide-cli` currently requires users to choose among four fixed source-to-target modes (`MathType -> OMML`, `OMML -> MathType`, `Legacy -> modern OMML`, and `Legacy -> modern MathType`), forcing multiple passes on real-world `.docx` files that mix OMML, legacy Equation Editor / WMF equations, and modern MathType OLE objects. Meanwhile, `Legacy -> modern OMML` already delegates to the same `to_omml` pipeline as `MathType -> OMML`, while `src/docx/upgrade.rs` duplicates ~1,000 lines of package/chunk orchestration from the forward pipeline.

Unifying conversion around **smart target selection** (`To OMML` and `To Modern MathType`) removes redundant modes, converts mixed 3-format documents in a single deterministic pass, and simplifies the core crate, CLI, desktop UI, and error reporting.

## What Changes

- **Unified single-pass `To Modern MathType` pipeline (`src/docx/`)**:
  - Extend the `convert*` pipeline so a single document pass automatically discovers and converts all equation forms in document order — `<m:oMath>` (OMML), `mc:AlternateContent` wrapping MathType OLE, MathType/legacy OLE runs (`Equation.DSMT4`, `Equation.3`, `Equation.2`), and standalone WMF/EMF metafiles containing MTEF — into modern `Equation.DSMT4` OLE objects with crisp vector EMF (or PNG) previews, retiring obsolete relationships and unreferenced media/OLE parts.
  - Add contextual **Auto** font sizing (`Options::font_pt: Option<f32>`, default `None`) that resolves each equation's point size from its `.docx` context (direct `<w:sz>` on equation/enclosing run → `<w:pPr><w:rPr><w:sz>` → adjacent paragraph text runs → paragraph/table style chain & `docDefaults` in `word/styles.xml` → `12.0 pt` fallback), while still supporting an explicit fixed `Some(pt)` override.
  - Add an internal `retypeset_modern: bool` field on `Options` (defaulting to `true` so all 3 equation types are normalized to the current layout engine, while keeping a clean hook to skip already-modern `Equation.DSMT4` equations later once layout stabilizes).
  - Emit structured `EquationDiagnostic` payloads for failures across all equation source kinds (OMML, legacy OLE/metafile, and existing MathType).
  - **BREAKING**: Retire the separate `src/docx/upgrade.rs` pipeline (`UpgradeTarget`, `UpgradeOptions`, `upgrade_legacy_mathtype_*` functions) and migrate its legacy/re-typeset decoding helpers and regression tests into the unified `To Modern MathType` pipeline.
- **Smart `To OMML` pipeline (`src/docx/to_omml/`)**:
  - Retain the existing unified single-pass `convert_to_omml*` behavior that already converts modern MathType (`Equation.DSMT4`), legacy OLE (`Equation.3`/`Equation.2`), `mc:AlternateContent`, and standalone WMF/EMF MTEF equations into native `<m:oMath>` while leaving existing OMML equations untouched.
- **Service API cleanup (`src/service/`, `src/bridge/protocol.rs`)**:
  - **BREAKING**: Restrict `ConvertDocumentRequest.target` to the two canonical targets `"omml"` and `"mathtype"`, removing legacy target aliases (`"upgrade_omml"`, `"upgrade_mathtype"`, `"legacy_to_*"`, `"upgrade_modern_*"`, `"mathtype_to_omml"`, `"omml_to_mathtype"`), and change `ConvertDocumentRequest.font_pt` to `Option<f32>` (`None` = Auto contextual sizing, `Some(pt)` = explicit fixed size).
- **CLI target-based interface (`src/cli/`)**:
  - Add `--to <mathtype|omml>` (defaulting to `mathtype` when omitted), retain `-r` / `--to-omml` as a shorthand alias for `--to omml`, and update `--font-size` to accept `auto` (default, contextual document sizing) or an explicit point value (`4`–`72`).
  - **BREAKING**: Remove `-u` / `--upgrade`, `--upgrade-target`, `UpgradeTargetArg`, and `upgraded_omml` / `upgraded_mathtype` default output suffixes.
- **Desktop Batch DOCX UI (`desktop/src/batch.rs`, `desktop/src/app/batch_ui.rs`, `desktop/src/settings.rs`)**:
  - Reduce `TARGETS` from 4 entries to 2 smart target entries: `("omml", "To OMML")` and `("mathtype", "To Modern MathType")`.
  - Decouple Batch DOCX font sizing from the Equation Editor's `font_pt` by adding a persisted, independent `batch_font_pt: Option<f32>` setting (default `None` = **Auto**) with an inline `Auto` / `Fixed (pt)` selector in the Batch DOCX toolbar (active for `To Modern MathType`).
  - Rely on existing bounds clamping in `desktop/src/settings.rs` without adding legacy index migration logic.
- **Error Report Export (`src/diagnostics/`, `src/cli/dispatch.rs`, `desktop/src/batch.rs`)**:
  - Export error report bundles uniformly for both `To OMML` and `To Modern MathType`, including failures originating from legacy OLE/metafile and existing MathType equations.
- **Project structure & documentation sync**:
  - Update architecture/module maps and usage documentation in `CODING_CONVENTIONS.md`, `README.md`, `tests/TESTING.md`, `src/lib.rs`, `src/docx/mod.rs`, `src/service/mod.rs`, and `src/bridge/protocol.rs` to reflect the retired `upgrade.rs` module and the two-target CLI/desktop model.

## Capabilities

### New Capabilities
- `docx-smart-conversion`: Target-oriented `.docx` equation conversion across the core library, service API, and CLI (`To Modern MathType` and `To OMML`) that automatically detects and converts mixed OMML, legacy Equation Editor / WMF, and existing MathType equations in a single deterministic pass.

### Modified Capabilities
- `desktop-batch-conversion`: Batch DOCX target selector simplifies to two smart target modes (`To OMML` and `To Modern MathType`).
- `docx-parallel-conversion`: Multi-core parallel and bounded-memory chunked `.docx` conversion requirements apply to the two unified target pipelines (`To Modern MathType` and `To OMML`) rather than three separate pipelines.
- `error-report-export`: Both unified DOCX conversion targets export per-equation diagnostics and error report bundles across all source equation formats, removing the legacy `upgrade` carve-out.

## Impact

- **Core crate (`src/`)**: `src/docx/{pipeline.rs, job.rs, options.rs, mod.rs, to_omml/mod.rs, upgrade.rs (removed)}`, `src/lib.rs`, `src/service/mod.rs`, `src/bridge/protocol.rs`, `src/diagnostics/bundle.rs`, `src/cli.rs`, `src/cli/{conversion.rs, dispatch.rs, paths.rs}`.
- **Desktop crate (`desktop/`)**: `desktop/src/batch.rs`, `desktop/src/app/batch_ui.rs`, `desktop/src/settings.rs`, and desktop batch/settings tests.
- **Tests & Docs**: `tests/conversion_matrix.rs`, `tests/perf_benchmark.rs`, `tests/TESTING.md`, `README.md`, `CODING_CONVENTIONS.md`.
- **Add-ins**: No changes required (Word, PowerPoint, WPS Writer, and WPS Presentation add-ins do not call `.docx` upgrade targets).
