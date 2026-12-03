# Tasks

## 1. Rust OMML Run Tokenization & Flat OPC Kind Hints

- [x] 1.1 Update `src/omml/decode.rs` to tokenize non-normal-text mixed OMML `<m:r>` runs (such as `=3`, `+2x`, `1+2=3`) into distinct `<mo>`, `<mn>`, and `<mi>` nodes (flattening multi-token runs into parent `<mrow>`) while preserving decimals (`3.14`), named functions (`sin`), and all existing `<mtext>` / `<mspace>` branches; add unit tests in `src/omml/decode.rs` and `src/mathml_to_latex.rs` verifying `\frac{1}{2}x=3` decodes without `\mathrm{=3}` and run `cargo test --lib omml mathml_to_latex`.
- [x] 1.2 Add explicit `"flat_opc_omml"` and `"flat_opc_mathtype"` input format hints in `src/docx/flat_opc/mod.rs` and `src/service/mod.rs` (keeping `"flat_opc"` and `"auto"` backward-compatible) so mixed packages decode the requested equation type deterministically; add unit and bridge tests in `src/docx/flat_opc/tests.rs` and `src/bridge/server/tests.rs` and verify with `cargo test --lib flat_opc bridge::server`.

## 2. WPS Writer Mixed Toggle LaTeX

- [x] 2.1 Refactor `runEquationToLatexBatch` and `ommlPackageToPlainText` / `replaceEquationWithLatex` in `wps-addin/main.js` into a two-phase MathType-first then OMML-second flow (tracking updated selection bounds across Phase 1, grouping same-paragraph OMML replacements into a single paragraph `InsertXML` pass, unifying progress/summary counts under one `actionId`, and sending explicit `"flat_opc_omml"` / `"flat_opc_mathtype"` hints); add regression tests in `tests/wps/test_wps_insertion.js` covering same-paragraph `[MathType] ... [OMML]`, `[OMML] ... [MathType]`, interleaved multi-equation paragraphs, and single-type selections, and verify with `node tests/wps/test_wps_insertion.js`.

## 3. Microsoft Word Mixed Toggle LaTeX & OMath Cleanup

- [x] 3.1 Update `word-template/EqnTide.bas` to add a clean `ReplaceWordOMathWithLatex` helper (`TrimTrailingRangeBreaks` + `mathRange.Delete` + `On Error Resume Next: om.Remove` before inserting `"$" & latex & "$"`) used in both bulk and chunked OMath replacement paths, reorder `ToggleLatexMacro` to convert MathType `InlineShapes` before `OMaths` with StoryLength-delta boundary tracking and unified progress counts, send explicit `"flat_opc_mathtype"` / `"flat_opc_omml"` hints on fallback snippet chunks, rebuild `word-template/EqnTide.dotm` via `python3 word-template/build_dotm.py`, add assertions in `tests/python/test_word_ribbon.py`, and verify with `python3 -m unittest tests/python/test_word_ribbon.py`.

## 4. PowerPoint & WPS Presentation Safe OMML Skipping

- [x] 4.1 Update `powerpoint-template/EqnTide.bas` so `ToggleSelectedShapes` and `ToggleSelectionText` safely skip unsupported native OMML `MathZones` without setting `bridgeAborted = True` or dropping queued MathType/LaTeX batches (showing a non-fatal informational notice only when the selection contains solely native OMML), rebuild `powerpoint-template/EqnTide.ppam` via `python3 powerpoint-template/build_ppam.py`, update `tests/python/test_powerpoint_ribbon.py`, and verify with `python3 -m unittest tests/python/test_powerpoint_ribbon.py`.
- [x] 4.2 Update `ToggleLatex` in `wps-slides-addin/main.js` so mixed selections of EqnTide MathType pictures, delimited LaTeX, and unsupported native/tagged OMML shapes convert all supported targets cleanly and show a non-error notice only when no supported targets exist (without probing unstable native math APIs); add regression tests in `tests/wps/test_wps_slides.js` and verify with `node tests/wps/test_wps_slides.js`.

## 5. Workspace Integration Verification

- [x] 5.1 Run full workspace validation and pre-commit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, plus `node tests/wps/test_wps_insertion.js`, `node tests/wps/test_wps_slides.js`, `python3 -m unittest tests/python/test_word_ribbon.py tests/python/test_powerpoint_ribbon.py`) and confirm zero warnings or failures.
