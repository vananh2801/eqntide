# Proposal: Fix Mixed MathType/OMML and Table-Cell OMML Toggle LaTeX Bugs

## Why

Toggling equations to LaTeX in WPS Writer inside table cells duplicates the final OMML paragraph instead of replacing it, and mixed MathType/OMML selections across WPS Writer, Word VBA, and the Rust bulk Flat OPC extractor can double-convert single dual-representation equations or mis-index paragraph `<m:oMath>` nodes.

## What Changes

- Fix `replaceOmmlParagraphXml` in WPS Writer so structural cell-end markers (`\r\u0007`) and single-paragraph document final breaks (`paragraph.Start === 0`) exclude the structural `\r`, trim leftover breaks cleanly, and verify the source OMML was removed instead of committing on `curEnd !== origDocEnd`.
- Fix `ommlPackageToPlainText` and `applyParagraphOmmlGroup` in WPS Writer so `<m:oMath>` indexing skips nested `<m:oMath>` elements and inactive `<mc:AlternateContent>` branches cleanly, and never inserts `<w:r>` directly inside a multi-equation `<m:oMathPara>`.
- Fix equation target deduplication, full `sourceEnd` replacement bounds, and `transitionToPhase2` range tracking in WPS Writer (`extraction.js`, `equation_to_latex.js`, `replacement.js`) so a single equation exposed across `InlineShapes`/`Fields`/`OMaths` cannot enter both phases or lose tail characters.
- Prevent Pass 1 (`InlineShapes`) and Pass 2 (`OMaths`) in Word VBA (`addins/word/EqnTide.bas`) from double-converting overlapping or nested equation spans, and align `alternate_content_branch` in `crates/eqntide/src/docx/flat_opc/batch_extract/containers.rs` with Word/WPS MCE rendering for `Requires="mtype"` dual containers.

## Capabilities

### Modified Capabilities
- `office-addin-batch-reliability`: Require table-cell end-of-cell OMML replacement safety, deduplicated single-target range tracking across mixed MathType/OMML phases, and visible top-level `<m:oMath>` paragraph XML rewriting.
- `bridge-addin-compute`: Require bulk Flat OPC `mc:AlternateContent` branch selection to respect `Requires="mtype"` fallback semantics when matching rendered Word/WPS `OMaths` and `InlineShapes`.

## Impact

- WPS Writer add-in scripts (`addins/wps-docs/scripts/extraction.js`, `replacement.js`, `equation_to_latex.js`) and tests (`tests/wps/test_wps_insertion.js`, `tests/wps/test_mutation_recovery.js`)
- Word VBA template source & binary (`addins/word/EqnTide.bas`, `addins/word/EqnTide.dotm`) and tests (`tests/python/test_word_ribbon.py`)
- Rust bulk Flat OPC extractor (`crates/eqntide/src/docx/flat_opc/batch_extract/containers.rs`, `decode.rs`, `mod.rs`, `tests.rs`)
