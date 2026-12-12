# Tasks

## 1. Rust Bulk Flat OPC AlternateContent Alignment

- [x] 1.1 Update `alternate_content_branch` in `crates/eqntide/src/docx/flat_opc/batch_extract/containers.rs` (and callers in `decode.rs` / `mod.rs`) so custom `Requires="mtype"` dual-equation choices resolve to `<mc:Fallback>` (matching Word/WPS rendered `OMaths` and `InlineShapes`) while recognized choices like `Requires="w14"` remain preferred; add unit tests in `crates/eqntide/src/docx/flat_opc/tests.rs` and verify with `cargo test -p eqntide flat_opc`.

## 2. WPS Writer Table-Cell & Boundary OMML Replacement

- [x] 2.1 Fix `replaceOmmlParagraphXml` in `addins/wps-docs/scripts/replacement.js` so table-cell end markers (`pEnd < paragraph.End`) and single-paragraph document tails (`paragraph.Start === 0 && pEnd === origDocEnd`) exclude the structural `\r`, delete any extra paragraph break emitted by `InsertXML` before `\r\u0007` or document end, and fail/rollback the mutation if source `OMaths` remain or a duplicate line is inserted; add table-cell multi-line OMML tests (2-line and 3-line cells ending in `\r\u0007`, plus single-paragraph doc) in `tests/wps/test_wps_insertion.js` and `tests/wps/test_mutation_recovery.js` and verify both pass.
- [x] 2.2 Replace `getElementsByTagNameNS(nsM, "oMath")` in `ommlPackageToPlainText` (`addins/wps-docs/scripts/replacement.js`) with MCE-aware top-level visible `<m:oMath>` traversal (skipping nested `<m:oMath>` and `Requires="mtype"` inactive branches) and avoid placing `<w:r>` directly inside multi-equation `<m:oMathPara>`; add tests covering nested `<m:oMath>`, `<mc:AlternateContent>`, and multi-equation `<m:oMathPara>` in `tests/wps/test_wps_insertion.js` and verify pass.

## 3. WPS Writer Target Deduplication & Phase 2 Tracking

- [x] 3.1 Update `findAllEquationTargetsInRange` and `findMathTypeFieldTargetsInRange` in `addins/wps-docs/scripts/extraction.js` to deduplicate using effective `[start, Math.max(end, sourceEnd || end)]` intervals and suppress duplicate `EMBED` field parsing when an indexed `InlineShape` overlaps `[sourceStart, sourceEnd]`, and update `applySingleEquationEntry` / `transitionToPhase2` in `addins/wps-docs/scripts/equation_to_latex.js` to pass full `sourceEnd` and `sourceRange` to `replaceEquationWithLatex` and preserve exact Phase 2 selection boundaries; add regression tests in `tests/wps/test_wps_insertion.js` and verify `node scripts/checks/check_addin_scripts.js` and `tests/wps/test_wps_insertion.js`.

## 4. Word VBA Mixed Pass Deduplication

- [x] 4.1 Guard `ToggleLatexMacro` in `addins/word/EqnTide.bas` against overlapping `InlineShapes` (Pass 1) and `OMaths` (Pass 2) spans as well as nested `OMath` ranges in `omList`; add regression assertions in `tests/python/test_word_ribbon.py`, rebuild `addins/word/EqnTide.dotm` via `python3 addins/word/build_dotm.py`, and verify `python3 -m unittest tests/python/test_word_ribbon.py`.

## 5. Cross-Workspace Verification

- [x] 5.1 Run all JS/Python add-in checks (`node scripts/checks/check_addin_scripts.js`, `tests/wps/test_*.js`, `tests/python/test_word_ribbon.py`, `tests/python/test_powerpoint_ribbon.py`) and all mandatory EqnTide Rust precommit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and verify zero warnings or failures.
- [x] 5.2 Verify live host behavior on Linux WPS Writer (3-line cell OMML, mixed MathType/OMML + nested + multi-`oMathPara`, and single-paragraph OMML) and real Microsoft Word on Win10 VM (mixed OLE + OMML + `Requires="mtype"` `AlternateContent`, 3-line cell OMML, single-paragraph OMML, `docs_d4.docx` two-way round-trip, multi-`oMath`/`eqArr`, and `A.docx`), feeding discovered WPS host edge cases (`hasAtomicCellBreakAtEnd` and `Math.min(curEnd, newTargetEnd + 32)`) back into `replacement.js` and its unit tests.
