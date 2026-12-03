# Design

## Context

See [proposal.md](proposal.md) for motivation and affected capabilities. Across the four host add-ins and Rust bridge, the current failure modes stem from four distinct root causes:

1. **WPS Writer (`wps-addin/main.js`)**: `findAllEquationTargetsInRange` merges `InlineShapes` (MathType) and `OMaths` (OMML) into one list sorted descending by `start`, and `runEquationToLatexBatch` processes chunks of up to 8 items in that order. When a paragraph contains `[MathType@4] ... [OMML@14]`, the OMML is replaced first via `replaceEquationWithLatex` -> `doc.Range(paragraph.Start, pEnd).InsertXML(xml)`. Rewriting the whole paragraph invalidates COM wrappers, alters offsets/baseline formatting, and changes the serialized XML signature of the earlier MathType object in the same chunk, triggering `"WPS changed the document while replacing at 4"`. In addition, single-item Flat OPC conversion sends `from: "auto"`, where `src/docx/flat_opc/mod.rs::document_math` always tries `metafile -> ole -> omml`.
2. **Microsoft Word (`word-template/EqnTide.bas`)**:
   - Both the bulk path (`ToggleLatexMacro`) and the chunked fallback (`FlushWordOMathBatch`) remove an `OMath` by calling `om.Remove`, collapsing `mathRange.SetRange omStart, omStart`, and inserting `"$" & latex & "$"`. In Word's Object Model, `OMath.Remove` unwraps the math zone into plain linearized text (`1/2x = 3`) rather than deleting its content, so `$...$` is inserted immediately in front of the leftover text (`$\frac{1}{2}x=3$1/2x = 3`).
   - Pass 1 mutates `OMaths` before Pass 2 queries `scope.InlineShapes`, which risks boundary drift when equations sit at `scope.Start`/`scope.End` and causes `omBatchRange.WordOpenXML` to include intermediate MathType OLE/EMF binaries between `OMaths`.
3. **Microsoft PowerPoint (`powerpoint-template/EqnTide.bas`) & WPS Presentation (`wps-slides-addin/main.js`)**:
   - Native OMML insertion and editing are intentionally disabled in presentation hosts (see `KNOWN_ISSUES.md`).
   - In PowerPoint, `ToggleSelectedShapes` calls `ConvertMathZoneToLatex` when encountering a shape with `MathZones.Count > 0`, which shows a blocking `MsgBox`, sets `bridgeAborted = True`, and returns immediately—dropping queued MathType picture batches and skipping remaining shapes.
   - In WPS Presentation, untagged native OMML shapes are ignored safely without probing native `MathZones` (which can trigger OOM on WPS Linux), while legacy tagged `mode === "omml"` shapes should also be skipped consistently under the native-OMML-unsupported policy without aborting mixed selections.
4. **Rust OMML decoder (`src/omml/decode.rs`)**: Word and WPS routinely combine adjacent upright characters into a single plain-styled math run, e.g. `<m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>=3</m:t></m:r>`. `handle_r` passes `"=3"` to `text_node`, where `is_number("=3")` and `is_operator("=3")` are both `false`, so it falls through to `<mi mathvariant="normal">=3</mi>`. `src/mathml_to_latex.rs` then wraps upright `<mi>` in `\mathrm{...}`, emitting `\mathrm{=3}`.

## Goals / Non-Goals

**Goals:**
- Convert any selection containing OMML alone, MathType alone, or both together cleanly in one Toggle LaTeX action on WPS Writer and Microsoft Word, with zero leftover plain-text OMML remainders and zero paragraph-clobbering aborts.
- Safely skip unsupported native OMML in mixed selections on PowerPoint and WPS Presentation so all selected MathType pictures and delimited LaTeX convert cleanly without error dialogs or aborted batches.
- Decode mixed upright OMML math runs such as `=3`, `+2x`, and `1+2=3` into standard `<mo>`, `<mn>`, and `<mi>` tokens so LaTeX output contains no spurious `\mathrm{=3}`.
- Keep existing performance budgets (chunked `/convert/snippets`, Word `/convert/flat-opc-batch`, UI yields, single `action_id`, and zero WPS Slides native math API probes).

**Non-Goals:**
- Enabling native OMML insertion, editing, or `.pptx` XML readback on PowerPoint or WPS Presentation (per confirmed Direction B and existing presentation specs).
- Changing LaTeX-to-Equation insertion modes or single-click Edit Equation behavior.

## Decisions

### 1. WPS Writer: Two-Phase MathType-First Execution + Per-Paragraph OMML Grouping
- **Decision**: Split `runEquationToLatexBatch` in `wps-addin/main.js` into two ordered phases under one `runToggleBatch` lifecycle (one progress pane, one `actionId`, one final summary):
  1. **Phase 1 (MathType / `InlineShapes`, `isOmml: false`)**: Process all MathType targets in reverse offset order in size-bounded chunks using plain `target.Text = "$...$"`. Because this never invokes `InsertXML`, it never invalidates COM wrappers or corrupts sibling equations. Track selection end shift (`updatedSelEnd = origSelEnd + (getDocEnd(doc) - origDocEnd)`).
  2. **Phase 2 (OMML / `OMaths`, `isOmml: true`)**: After Phase 1 completes, re-resolve the OMML targets inside `doc.Range(selStart, updatedSelEnd)` (or keep the original list directly when Phase 1 had 0 MathType targets). Group OMML targets that belong to the same paragraph so a paragraph with multiple OMMLs performs **one** `ommlPackageToPlainText` rewrite (replacing all converted ordinals in descending ordinal order within the parsed XML DOM) and **one** `doc.Range(paragraph.Start, pEnd).InsertXML(xml)` call.
- **Why over interleaved replacement**: Any interleaved reverse-offset order fails whenever a MathType precedes an OMML in the same paragraph because WPS requires paragraph-level `InsertXML` to exit OMML editing context. Replacing all MathType objects first guarantees zero selected MathType OLE objects ever pass through `InsertXML`.
- **Fallback/Edge Case**: If an *unselected* MathType exists earlier in the same paragraph as a selected OMML, WPS still preserves it in `paragraph.WordOpenXML`; Phase 2 will not attempt to touch unselected items, so no signature mismatch occurs.

### 2. Explicit Flat OPC Kind Hints for Mixed Snippets
- **Decision**: Support explicit input format hints `"flat_opc_omml"` and `"flat_opc_mathtype"` in `src/service/mod.rs` and `src/docx/flat_opc/mod.rs` (alongside existing `"flat_opc"` and `"auto"`, which remain unchanged for backward compatibility):
  - `"flat_opc_omml"` extracts `<m:oMath>` first (ignoring sibling OLE/metafile parts).
  - `"flat_opc_mathtype"` extracts MathType metafile/OLE first (ignoring sibling `<m:oMath>`).
- **Host usage**: WPS Writer sends `from: eq.isOmml ? "flat_opc_omml" : "flat_opc_mathtype"` in `batchEquationToLatex` and single-target Toggle LaTeX; Word sends `"flat_opc_omml"` for OMath fallback chunks and `"flat_opc_mathtype"` for InlineShape fallback chunks.
- **Why over keeping `"auto"`**: Eliminates any ambiguity if a host's `Range.WordOpenXML` fragment ever includes an adjacent equation or unreferenced binary part.

### 3. Microsoft Word: Clean OMath Deletion + MathType-Before-OMML Pass Order
- **Decision (OMath deletion)**: Introduce a shared helper `ReplaceWordOMathWithLatex(om, latexStr)` used by both bulk (`CallConvertFlatOpcBatch`) and chunked (`FlushWordOMathBatch`) replacement loops:
  1. Snapshot `mathRange = om.Range.Duplicate`, `omStart = mathRange.Start`.
  2. Call `TrimTrailingRangeBreaks mathRange` so display equations (`oMathPara`) never delete the trailing paragraph mark.
  3. Delete equation contents via `mathRange.Delete`.
  4. Best-effort remove any leftover empty `OMath` shell via `On Error Resume Next: om.Remove: Err.Clear: On Error GoTo ...`.
  5. Re-anchor `mathRange.SetRange omStart, omStart`, assign `mathRange.Text = "$" & latexStr & "$"`, and reset `Position = 0`, `Subscript = False`, `Superscript = False`.
- **Decision (Pass order & stable bounds)**: Run the `InlineShapes` (MathType) pass **before** the `OMaths` pass, tracking `origStart`, `origEnd`, and `origStoryLen` before Pass 1 so Pass 2 restores `scope.SetRange origStart, origEnd + (scope.StoryLength - origStoryLen)` (clamped to story bounds) before scanning `scope.OMaths` (with `atCaret` fallback to `sel.OMaths`). Maintain a single cumulative progress counter across both passes.
- **Why over OMaths-first**:
  - Deleting MathType shapes first ensures Pass 2's `omBatchRange.WordOpenXML` contains no heavy MathType OLE/EMF binaries in between `OMaths`.
  - Reconstructing `scope` via `origStart` and `StoryLength` delta prevents boundary shrinkage when an equation sits at the start or end of the user's highlight.

### 4. Presentation Hosts (PowerPoint & WPS Slides): Non-Aborting OMML Skip
- **Decision (PowerPoint `powerpoint-template/EqnTide.bas`)**:
  - Remove `bridgeAborted = True` and immediate `MsgBox` from `ConvertMathZoneToLatex` (or replace the call site in `ToggleSelectedShapes` with a `skippedOmml` counter).
  - In `ToggleSelectedShapes`, encountering a shape with `MathZones.Count > 0` (when no delimited LaTeX matched in that shape) increments `skippedOmml` and continues iterating so all EqnTide picture shapes and delimited LaTeX textboxes in the selection still queue, flush, and convert.
  - Only when `Not anyHandled And skippedOmml > 0` (selection contains exclusively unsupported native OMML) show a single non-fatal informational `MsgBox` without calling `ReportClientError`.
  - In `ToggleSelectionText`, if no delimited LaTeX matched and overlapping `MathZones` exist, show the same non-fatal informational `MsgBox` without calling `ReportClientError`.
- **Decision (WPS Presentation `wps-slides-addin/main.js`)**:
  - Continue avoiding any `TextRange2` / `MathZones` COM probes (preserving OOM safety on WPS Linux).
  - In `ToggleLatex`, skip shapes whose `readMeta(shape)` reports `mode === "omml"` (incrementing `skippedOmml`) rather than treating them as convertible MathType pictures, matching `EditEquation`'s OMML restriction. Untagged native OMML shapes already produce `readMeta === null` and no delimited LaTeX cue, so they are skipped safely.
  - Only when no supported MathType pictures or delimited LaTeX exist and `skippedOmml > 0`, show a non-error informational notice.

### 5. Rust OMML Mixed Run Tokenization (`src/omml/decode.rs`)
- **Decision**: Keep all existing `<mtext>` branches in `handle_r` untouched (`is_nor`, all-space runs, and `sty="p"` runs containing spaces or non-ASCII Latin/Vietnamese letters) and keep `unicode_space_em` `<mspace>` untouched. For the remaining math-mode `<m:r>` runs, introduce a deterministic run tokenizer `tokenize_math_run(text: &str) -> Vec<MathNode>` that splits mixed runs while preserving single-kind runs:
  - Fast path: if the trimmed text is already a pure number (`is_number`), pure operator (`is_operator`), or pure non-operator/non-digit identifier (such as `sin`, `cos`, `x`, `ab`), emit a single `<mn>`, `<mo>`, or `<mi>` exactly as today.
  - Mixed path: scan characters left-to-right into contiguous tokens:
    - **Number token (`<mn>`)**: ASCII digits, keeping an interior decimal separator (`.` or `,`) only when immediately followed by an ASCII digit (e.g. `3.14` -> `<mn>3.14</mn>`, while `3,` at end splits into `<mn>3</mn>` + `<mo>,</mo>`).
    - **Operator token (`<mo>`)**: Each character matching single-character `is_operator` (emitting individual `<mo>` tokens so `=3` -> `<mo>=</mo><mn>3</mn>`, `(-1)` -> `<mo>(</mo><mo>-</mo><mn>1</mn><mo>)</mo>`).
    - **Identifier token (`<mi>`)**: Contiguous non-digit, non-operator, non-whitespace characters (so `sin` or `x` stays `<mi>`).
    - Ignore interior ASCII whitespace between tokens in mixed math runs (spaces in text runs are already routed to `<mtext>` before tokenization).
  - Apply the run's `mathvariant` attribute (`bold`, `double-struck`, `normal`, etc.) to each emitted token; since `mathml_to_latex.rs` only triggers `\mathrm{...}` for `variant == "normal"` on `<mi>` (not `<mo>` or `<mn>`), `<mo mathvariant="normal">=</mo><mn mathvariant="normal">3</mn>` serializes cleanly as `=3` while `<mi mathvariant="normal">sin</mi>` still serializes as `\sin` and `<mi mathvariant="normal">d</mi>` still serializes as `\mathrm{d}`.
  - When `handle_r` produces multiple tokens, return them inside an `<mrow>` (or flatten into the parent `<mrow>` in `children_to_mrow` / `convert`) so downstream normalizers and `mathml_to_latex` see flat sibling `<mo>`, `<mn>`, `<mi>` nodes.

## Risks / Trade-offs

- **[Risk] WPS Writer selection end shift after Phase 1 when `InsertXML` or ZWNJ cleanup changes document length** -> Track `origDocEnd = getDocEnd(doc)` before Phase 1 and update `updatedSelEnd = origSelEnd + (getDocEnd(doc) - origDocEnd)` (clamped to `[selStart, getDocEnd(doc)]`), and keep `expectedEnd` synchronized after every replacement in both phases.
- **[Risk] Microsoft Word `mathRange.Delete` on a display `OMath` (`oMathPara`) could merge paragraphs if the range includes trailing `vbCr`** -> Always run `TrimTrailingRangeBreaks mathRange` before `mathRange.Delete`, and wrap the follow-up `om.Remove` in `On Error Resume Next` so both "Delete removed the whole OMath" and "Delete left an empty OMath box" behave identically.
- **[Risk] Tokenizing OMML `<m:r>` runs could inadvertently split a decimal number or change an existing OMML decode test** -> Preserve the fast path for pure `is_number`, `is_operator`, and pure identifier runs, keep `.` / `,` inside `<mn>` when flanked by digits, and run the full Rust test suite (`cargo test --workspace`) to verify zero regressions across all existing OMML/MTEF/LaTeX roundtrip tests.
- **[Risk] Rebuilding `.dotm` and `.ppam` binary templates** -> Rebuild both archives with `word-template/build_dotm.py` and `powerpoint-template/build_ppam.py` and verify via `tests/python/test_word_ribbon.py` and `tests/python/test_powerpoint_ribbon.py`.
