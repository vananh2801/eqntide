# Proposal

## Why

Invoking **Toggle LaTeX** on a selection that mixes OMML and MathType equations currently fails or corrupts output across EqnTide's Office and WPS add-ins: WPS Writer aborts mid-batch after paragraph-level OMML `InsertXML` invalidates earlier MathType objects in the same paragraph, Microsoft Word leaves linearized plain-text copies behind when removing `OMath` containers (`$\frac{1}{2}x\mathrm{=3}$1/2x = 3`), PowerPoint aborts and drops queued MathType conversions upon encountering a native OMML `MathZone`, and the Rust OMML decoder wraps mixed upright runs such as `=3` in spurious `\mathrm{=3}`. Users need Toggle LaTeX to work reliably whether a selection contains OMML alone, MathType alone, or both together.

## What Changes

- **WPS Writer (`wps-addin/main.js`)**: Reorder mixed equation-to-LaTeX batch toggling so MathType (`InlineShapes`) convert to plain-text `$...$` before OMML (`OMaths`) perform paragraph-level `InsertXML`, group same-paragraph OMML replacements cleanly without clobbering adjacent MathType objects, preserve unified progress and summary counts across both equation types, and pass explicit Flat OPC kind hints so mixed packages never decode the wrong equation type.
- **Microsoft Word (`word-template/EqnTide.bas`)**: Fix `OMath` removal during Toggle LaTeX so the equation's content is deleted before removing any remaining empty `OMath` container (eliminating leftover linearized text like `1/2x = 3`), and convert MathType `InlineShapes` before `OMaths` (with stable selection boundaries and unified progress) so mixed selections convert cleanly without range drift or pulling intermediate MathType binaries into OMML batch XML.
- **Microsoft PowerPoint (`powerpoint-template/EqnTide.bas`)**: Stop `ConvertMathZoneToLatex` from popping a blocking error dialog and setting `bridgeAborted = True` / `Exit Sub` mid-loop. Safely skip unsupported native OMML shapes and `MathZones` in mixed selections so all MathType pictures and delimited LaTeX convert cleanly, and display a non-fatal informational notice only when the selection contains solely unsupported native OMML.
- **WPS Presentation (`wps-slides-addin/main.js`)**: Ensure mixed selections containing MathType pictures, delimited LaTeX, and unsupported native OMML shapes convert all supported targets cleanly without errors and without probing unstable native math APIs.
- **Rust OMML decoder (`src/omml/decode.rs`)**: Tokenize mixed math runs (such as `<m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>=3</m:t></m:r>`) into separate `<mo>`, `<mn>`, and `<mi>` nodes rather than classifying the entire run as a single `<mi mathvariant="normal">`, eliminating spurious `\mathrm{=3}` wrappers while preserving normal-text `<mtext>` runs, decimal numbers, and named functions.

## Capabilities

### New Capabilities

### Modified Capabilities

- `office-addin-batch-reliability`: Mixed OMML and MathType selections in Word and WPS Writer convert both equation types reliably in one Toggle LaTeX action without paragraph `InsertXML` clobbering MathType targets or leaving linearized OMML text behind.
- `powerpoint-macro-addin`: Toggle LaTeX in PowerPoint safely skips unsupported native OMML shapes/MathZones during mixed selections so all selected MathType pictures and delimited LaTeX still convert cleanly.
- `wps-slides-addin`: Toggle LaTeX in WPS Presentation safely skips unsupported native OMML equations during mixed selections while converting all supported MathType pictures and delimited LaTeX without error.
- `text-and-unit-space-fidelity`: Mixed upright OMML math runs containing operators, numbers, and identifiers tokenize into standard `<mo>`, `<mn>`, and `<mi>` elements instead of a single upright `<mi>` that emits spurious `\mathrm{...}`, while preserving normal-text `<mtext>` and space fidelity.

## Impact

- **Add-ins & Templates**: `wps-addin/main.js`, `word-template/EqnTide.bas` (+ rebuilt `word-template/EqnTide.dotm`), `powerpoint-template/EqnTide.bas` (+ rebuilt `powerpoint-template/EqnTide.ppam`), `wps-slides-addin/main.js`.
- **Rust Core & Bridge**: `src/omml/decode.rs`, `src/docx/flat_opc/mod.rs` (optional explicit format/kind hint if needed for single-item `/convert/snippets`), `src/service/mod.rs`.
- **Tests**: Node.js WPS Writer & WPS Slides test suites (`tests/wps/test_wps_insertion.js`, `tests/wps/test_wps_slides.js`), Python Word/PowerPoint template checks (`tests/python/test_word_ribbon.py`, `tests/python/test_powerpoint_ribbon.py`), and Rust unit/integration tests (`src/omml/decode.rs`, `src/mathml_to_latex.rs`, `src/bridge/server/tests.rs`).
