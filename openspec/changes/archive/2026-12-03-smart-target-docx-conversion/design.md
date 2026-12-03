# Design

## Context

See `proposal.md` for motivation and scope. Currently, `src/docx/` maintains three separate `.docx` conversion pipelines:

- `src/docx/pipeline.rs` + `src/docx/job.rs`: converts `<m:oMath>` (OMML) into `Equation.DSMT4` OLE + EMF/PNG preview, returning `Vec<EquationDiagnostic>`.
- `src/docx/to_omml/mod.rs`: converts modern `Equation.DSMT4`, legacy `Equation.3`/`Equation.2`, `mc:AlternateContent`, and standalone `.wmf`/`.emf` MTEF metafiles into `<m:oMath>`, returning `Vec<EquationDiagnostic>`.
- `src/docx/upgrade.rs`: delegates `UpgradeTarget::ModernOmml` straight to `to_omml` (100% duplicate of `To OMML`), while `UpgradeTarget::ModernMathType` duplicates package scanning, chunked Rayon preparation, XML splicing, baseline sanitization, and orphan cleanup to convert OLE/metafile equations (without touching `<m:oMath>` and without returning `EquationDiagnostic`).

Above the core crate, `src/service/mod.rs` exposes 4 target groups with 8+ string aliases, `src/cli/` splits flags into default vs `--to-omml` vs `--upgrade --upgrade-target`, and `desktop/src/batch.rs` lists 4 dropdown entries. No Word, PowerPoint, or WPS add-in invokes `.docx` upgrade targets.

## Goals / Non-Goals

**Goals:**
- Unify `To Modern MathType` into a single-pass, bounded-memory, chunked-parallel pipeline over mixed `.docx` documents containing OMML, legacy Equation Editor / WMF, and existing modern MathType equations.
- Eliminate the duplicated `src/docx/upgrade.rs` pipeline and obsolete target aliases across `src/docx/`, `src/service/`, `src/cli/`, and `desktop/`.
- Preserve existing streaming ZIP pass-through, atomic file commits, cooperative cancellation, deterministic document-order numbering, and per-equation error isolation.
- Emit structured `EquationDiagnostic` entries (with XML or binary OLE/metafile payloads) uniformly across both targets and all source equation formats.
- Keep `Options::retypeset_modern: bool` (default `true`) so skipping already-modern `Equation.DSMT4` can be enabled later without redesigning the pipeline.
- Keep project structure documentation (`CODING_CONVENTIONS.md`, `README.md`, `tests/TESTING.md`, and module `//!` headers) synchronized with the refactored module layout.

**Non-Goals:**
- Changing Office/WPS add-in snippet conversion or presentation slide equation handling.
- Adding a desktop UI toggle for `retypeset_modern` in this change (deferred until the layout engine stabilizes).
- Implementing settings migration for old `batch_target` indices `2`/`3` (existing bounds clamping to `0` is sufficient).

## Decisions

### 1. Single-pass `MathNode`-convergent `To Modern MathType` pipeline

All convertible sources inside each story XML part (`document.xml`, headers, footers, footnotes, endnotes) are collected in a single depth-first document-order walk before chunked parallel preparation:

```text
Story XML part (document.xml / header / footer / footnote / endnote)
  |
  v
collect_mathtype_items (document-order walker)
  |-- [1] mc:AlternateContent with MathType OLE ---> WorkKind::AlternateContent
  |       (stops recursion so <mc:Fallback><m:oMath> is NOT double-collected)
  |-- [2] w:r with MathType/Legacy OLE ------------> WorkKind::OleRun
  |-- [3] w:r with standalone WMF/EMF imagedata ---> WorkKind::MetafileRun
  +-- [4] m:oMath ---------------------------------> WorkKind::Omml
  |
  v
Chunked Rayon pass (CHUNK_SIZE = 128, transient PartLookup per chunk)
  |-- Decode to MathNode (omml_to_mathml / ole_to_mathml / metafile MTEF)
  |-- Check check_mathtype_unsupported(&mathml) -> Skipped
  +-- Shared encode: MathNode -> MTEF 5.0 -> OLE .bin + EMF/PNG preview
  |
  v
Deterministic DOM assembly (document order)
  |-- Allocate oleObjectN.bin / equationN.{emf,png} / rId* monotonically
  |-- Splice replacement run (or mc:AlternateContent when EmbedMode::OmmlFallback)
  |-- Record retired rIds from replaced OLE/metafile/AlternateContent items
  |-- Run sanitize_document_baselines(&mut doc_root)
  +-- Cleanup unreferenced retired parts at package end
```

- **Why single-pass over two-pass (OMML pass then Upgrade pass)**: Two passes would parse, rewrite, and re-serialize XML/rels twice, double-count or skew equation indices across mixed files, risk `equationN.emf` naming collisions, and risk re-converting OMML fallbacks or newly written OLE objects on the second pass. Single-pass handles all 3 formats coherently with one ZIP read/write cycle and one `ConversionSummary`.
- **Handling `Options::retypeset_modern`**: When `retypeset_modern == false`, the walker/preparer classifies an `OleRun` whose sole `o:OLEObject` has `ProgID` starting with `"Equation.DSMT"` (excluding `Equation.3`/`Equation.2`) as `NotAnEquation` / untouched, leaving it in place while still converting OMML, `Equation.3`/`Equation.2`, and standalone WMF/EMF metafiles. Default is `true` in `Options::default()`.
- **Part index collision safety**: Use `next_package_part_indices(&package)` (scanning both `word/embeddings/oleObject*.bin` and `word/media/equation*.*`) at package start so newly generated previews never collide with existing media in mixed documents.
- **Module layout**: Retire `src/docx/upgrade.rs` and fold legacy/OLE/metafile decoding helpers into a clean submodule under `src/docx/` (keeping each file under ~600–800 lines per `CODING_CONVENTIONS.md`, e.g., `src/docx/job.rs` or a focused `src/docx/to_mathtype/` directory module if splitting improves clarity while preserving `src/docx/pipeline.rs` public entry points `convert*`). Move all `upgrade.rs` unit tests (legacy WMF, `Equation.3`, `AlternateContent` fallback, `DSMT4` re-typeset, file/bytes parity) to test `convert*`.

### 2. Handling `EmbedMode::OmmlFallback` and `PreviewFormat` on OLE/Metafile items

- When `Options.preview == PreviewFormat::Png`, the shared encode stage renders PNG previews for all converted items (OMML and legacy alike); default remains `PreviewFormat::Emf` with embedded MTEF.
- When `Options.mode == EmbedMode::OmmlFallback`:
  - `WorkKind::Omml` wraps the new OLE object with the original `<m:oMath>` fallback (unchanged).
  - `WorkKind::AlternateContent` preserves any existing `<mc:Fallback><m:oMath>` or encodes `MathNode -> OMML` if absent.
  - `WorkKind::OleRun` / `WorkKind::MetafileRun` encodes `MathNode -> OMML` for the fallback branch (or falls back cleanly to `Preview` if OMML fallback is not requested).

### 3. Clean removal of legacy upgrade APIs & target aliases

- **Core crate (`src/docx/`, `src/lib.rs`)**: Remove `UpgradeTarget`, `UpgradeOptions`, and `upgrade_legacy_mathtype_*` functions. `convert*` and `convert_to_omml*` become the sole two `.docx` conversion families.
- **Service (`src/service/mod.rs`, `src/bridge/protocol.rs`)**: Accept only `"omml"` and `"mathtype"` in `ConvertDocumentRequest.target`; reject all other values with `ServiceError::new(400, ...)`.
- **Diagnostics (`src/diagnostics/bundle.rs`)**: Normalize operation labels strictly around `"convert-omml"` / `"omml"` and `"convert-mathtype"` / `"mathtype"` without legacy alias sprawl; remove the `upgrade` exclusion in `src/cli/dispatch.rs` and `desktop/src/batch.rs`.
- **CLI (`src/cli.rs`, `src/cli/{conversion.rs, dispatch.rs, paths.rs}`)**:
  - Add `--to <TARGET>` with `TargetArg { Mathtype, Omml }`, defaulting to `Mathtype` when neither `--to` nor `--to-omml` is provided.
  - Keep `-r, --to-omml` as a shorthand conflicting with `--to` (or mapping to `TargetArg::Omml`).
  - Remove `-u, --upgrade`, `--upgrade-target`, and `UpgradeTargetArg`.
  - `output_suffix(target)` returns `"omml"` or `"mathtype"` cleanly.
- **Desktop (`desktop/src/batch.rs`)**:
  - `TARGETS = &[("omml", "To OMML"), ("mathtype", "To Modern MathType")]`.
  - Keep `desktop/src/settings.rs` existing clamp (`if self.batch_target >= batch::TARGETS.len() { self.batch_target = 0; }`).

### 4. Structured diagnostics for legacy/OLE/metafile failures in `To Modern MathType`

When decoding or encoding fails on a non-OMML item during `To Modern MathType`:
- Capture the failing part name, 1-based equation index, pipeline stage (`"ole_decode"`, `"metafile_decode"`, `"mtef_encode"`, `"ole_build"`, `"render_preview"`), human-readable error message, and binary payload `(basename, raw_bytes)` for OLE `.bin` or `.wmf`/`.emf` metafiles (mirroring `src/docx/to_omml/mod.rs`).
- Preserve error isolation: failed equations remain untouched in the output document and their old `rId`s are NOT retired.

### 5. Contextual `Auto` font sizing for both smart DOCX targets (`To Modern MathType` & `To OMML`)

Previously, `Options.font_pt: f32` forced a single fixed size (`12.0 pt` in CLI, or the Equation Editor's `self.font_pt` in Desktop Batch — which could be e.g. `72.0 pt` from slide editing), while `To OMML` emitted `<m:r><w:rPr><w:rFonts .../></w:rPr>` with no `<w:sz>`/`<w:szCs>` so Word inherited the document's `Normal` style or `<w:pPr>` (e.g. `14 pt`) even when surrounding visible text runs were `12 pt`.

- **Option representation**: Both `Options.font_pt`, `ToOmmlOptions.font_pt`, and `ConvertDocumentRequest.font_pt` use `Option<f32>` (`None` = Auto contextual sizing, default; `Some(pt)` = explicit fixed size).
- **Document style table (`src/docx/font_size.rs`)**: Parse `word/styles.xml` once per package into a lightweight lookup holding `docDefaults` (`<w:docDefaults><w:rPrDefault><w:rPr><w:sz>`), default paragraph style id, and per-style `(basedOn, rPr.sz)` for paragraph and table styles.
- **Per-equation context resolution** (shared by both `To Modern MathType` and `To OMML`):
  1. Direct `<w:sz>` (or `<w:szCs>` fallback) inside `<m:oMath>`'s first `<m:r><w:rPr>` / `<m:ctrlPr>` (for OMML) or on the enclosing `<w:r><w:rPr>` (for OLE/metafile/AlternateContent).
  2. Nearest sibling text run (`<w:r>` containing `<w:t>` with `<w:rPr><w:sz>`) in the same `<w:p>` (preferring nearest preceding text run, falling back to nearest following text run — placed ahead of `<w:pPr><w:rPr>` so stale invisible paragraph-mark sizes do not override visible surrounding text runs).
  3. Enclosing `<w:p><w:pPr><w:rPr><w:sz>` (covers display/equation-only paragraphs and paragraphs whose text runs inherit `pPr`).
  4. Enclosing paragraph style `<w:pStyle>` (or default paragraph style) walking `<w:basedOn>` chains with cycle protection.
  5. Enclosing table style `<w:tblStyle>` in `word/styles.xml` if inside `<w:tbl>`.
  6. `docDefaults` `<w:sz>` in `word/styles.xml`.
  7. Fallback `12.0 pt`.
  Half-point values (`w:val / 2.0`) are validated and clamped to `4.0..=72.0` pt (ignoring zero/non-numeric values).
- **Applying size in `To OMML`**: `crate::omml::encode::apply_math_font_size(&mut omml, effective_font_pt)` writes `<w:sz w:val="N"/>` and `<w:szCs w:val="N"/>` (half-points, ordered after `<w:rFonts>` per ECMA-376) into every `<m:r><w:rPr>` and `<m:ctrlPr><w:rPr>` inside emitted `<m:oMath>` elements so Word/WPS honors the resolved size instead of falling back to `Normal`.
- **CLI & Desktop decoupling**:
  - CLI `--font-size` accepts `auto` (default → `None`) or a numeric value `4..=72` (`Some(pt)`) for both `--to mathtype` and `--to omml`.
  - Desktop persists `batch_font_pt: Option<f32>` (default `None` = Auto) in `settings.json`, exposes a compact `Auto` / `Fixed` (`pt`) control on the Batch DOCX toolbar active for both `To OMML` and `To Modern MathType`, and never passes the Editor's `self.font_pt` into batch runs.

## Risks / Trade-offs

- **[Risk] Double-processing `<m:oMath>` inside `mc:AlternateContent` or nested wrappers** → Mitigation: Check `mc:AlternateContent` (containing MathType OLE) before recursing into children in the unified walker, and add explicit unit tests covering `AlternateContent` + standalone OMML + legacy OLE + standalone WMF in the same document.
- **[Risk] Preserving untouched non-equation runs/images inside mixed `<w:r>` runs** → Mitigation: For `WorkKind::MetafileRun`, check whether the `.wmf`/`.emf` actually carries embedded MTEF; if not (regular document illustration), return `NotAnEquation` and leave the run completely untouched and uncounted. For multi-object `<w:r>` runs, preserve non-equation sibling children or handle each OLE cleanly just like `to_omml`.
- **[Risk] Retiring `rId`s still referenced by another run (shared image/OLE relationships)** → Mitigation: Retain `obsolete_relationship_ids(&doc_root, converted_rids)` and package-wide `cleanup_unreferenced_files(&mut package, &candidate_files_to_remove)` so files are only removed when zero references remain anywhere in the package.
- **[Risk] File size growth in `src/docx/job.rs` or `pipeline.rs`** → Mitigation: Split the unified `To Modern MathType` implementation cleanly into focused submodules (respecting the ~600–800 line guideline in `CODING_CONVENTIONS.md`) and update `CODING_CONVENTIONS.md` / module headers to match the exact resulting layout.
- **[Risk] Stale tests or documentation referencing removed `--upgrade` or 4-target indices** → Mitigation: Dedicated tasks update unit tests, `tests/conversion_matrix.rs`, `tests/perf_benchmark.rs`, `desktop` tests, `README.md`, `CODING_CONVENTIONS.md`, and `tests/TESTING.md`, verified via the full 4-command workspace gate (`fmt`, `clippy`, `test`, `doc`).
