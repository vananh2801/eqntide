# Proposal

## Why

Toggle LaTeX in Microsoft Word and WPS Writer currently treats every converted LaTeX expression as inline and wraps every MathType equation back into single-dollar `$...$` delimiters. Users toggling display math (`$$...$$` or `\[...\]`) do not get a centered standalone equation line, and toggling centered MathType equations back to LaTeX loses their display status instead of emitting unified `$$...$$` delimiters.

## What Changes

- Add bidirectional inline vs. centered display ("centerline") equation recognition and layout handling for Toggle LaTeX in Microsoft Word (`addins/word/EqnTide.bas`) and WPS Writer (`addins/wps-docs/`).
- **LaTeX -> MathType (`$$...$$` and `\[...\]`)**:
  - Format standalone display formulas onto a centered paragraph (`Alignment = Center`, zeroed first-line indent) while trimming surrounding horizontal whitespace.
  - Automatically split paragraphs when a display formula appears mixed with surrounding prose on the same line, placing the equation on its own centered paragraph and preserving original alignment and indentation on the before/after prose paragraphs.
  - Keep `$...$`, `\(...\)`, and bare LaTeX selections inline as before.
  - Extend collapsed-caret LaTeX detection to scan bounded contiguous non-empty paragraphs within the same story/cell so multi-paragraph `$$...$$` and `\[...\]` blocks toggle cleanly without manual highlighting.
- **MathType / OMML -> LaTeX**:
  - Detect centered standalone MathType equations (sole content of a centered paragraph or `MTDisplayEquation` style) as well as display OMML (`oMathPara` / `wdOMathDisplay` or standalone centered inline OMML) and emit unified `$$...$$` delimiters.
  - Keep inline equations and standalone left-aligned equations wrapped in `$...$` so round-trip toggling does not unexpectedly center non-display lines.
  - Preserve centered paragraph alignment (`Center`) on paragraphs containing toggled `$$...$$` output (including when native OMML `oMathPara` wrappers are removed).
- Keep PowerPoint and WPS Slides unchanged (floating picture equations are out of scope).

## Capabilities

### New Capabilities
- `office-toggle-display-equations`: Bidirectional inline vs. centered display (centerline) recognition, paragraph splitting/centering, multi-paragraph caret scanning, and unified `$$...$$` round-tripping for Toggle LaTeX in Microsoft Word and WPS Writer.

### Modified Capabilities
<!-- No existing capability requirements are altered; existing mutation safety, batch reliability, and inline continuation formatting guarantees remain in force. -->

## Impact

- **Microsoft Word add-in**: `addins/word/EqnTide.bas` and rebuilt `addins/word/EqnTide.dotm` via `addins/word/build_dotm.py`.
- **WPS Writer add-in**: `addins/wps-docs/scripts/` (`document.js`, `extraction.js`, `insertion.js`, `latex_to_equation.js`, `equation_to_latex.js`, `replacement.js`, `toggle.js`, `formatting.js`).
- **Tests**: Node unit tests under `tests/wps/` (mock Writer host + display/inline round-trip, splitting, multi-paragraph caret, table cell, and mutation safety tests) and Python tests under `tests/python/test_word_ribbon.py` (VBA constants, display/centerline helpers, and `.dotm` packaging checks).
- **Unchanged**: Rust bridge `/analyze/latex` already returns exact `delimiter` values (`$`, `\(`, `$$`, `\[`) and allows single line breaks inside display delimiters; PowerPoint VBA and WPS Slides remain unchanged.
