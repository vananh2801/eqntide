# Design

## Context

See `proposal.md` for motivation. Five interacting bugs were found across Toggle LaTeX and bulk Flat OPC extraction:

1. **Table-cell final line duplication (`addins/wps-docs/scripts/replacement.js`):** `replaceOmmlParagraphXml` strips `\u0007` via `trimTrailingTableMarkers` but only sets `excludeFinalBreak` when `paragraph.Start > 0 && pEnd === origDocEnd`. For the last paragraph of a table cell (ending in `\r\u0007` while `origDocEnd > pEnd`) or a single-paragraph document (`paragraph.Start === 0`), `paragraphTarget` includes the structural `\r`. WPS `InsertXML` inserts the rewritten `<w:p>` before the structural `\r\u0007`, leaving the original OMML paragraph intact below the new LaTeX line, and `curEnd !== origDocEnd` returns `true` so `withWriterMutation` commits the duplication.
2. **Unsafe `<m:oMath>` DOM indexing & `<m:oMathPara>` replacement (`addins/wps-docs/scripts/replacement.js`):** `ommlPackageToPlainText` uses `getElementsByTagNameNS(nsM, "oMath")`, counting nested `<m:oMath>` elements and hidden `<mc:AlternateContent>` branches that `doc.OMaths` skips. Replacing one child `<m:oMath>` inside a multi-equation `<m:oMathPara>` also places `<w:r>` directly under `<m:oMathPara>`.
3. **Marker-length truncation & Phase 2 drift (`addins/wps-docs/scripts/extraction.js`, `equation_to_latex.js`):** `processShape` sets `end: Math.min(sEnd, sStart + 1)` while keeping `sourceEnd: sEnd`. Both `findAllEquationTargetsInRange` deduplication (`list[k].start >= uniqueList[last].end`) and `applySingleEquationEntry` (`replaceEquationWithLatex(..., item.end)`) use the truncated `end` instead of `sourceEnd`. In addition, `transitionToPhase2` re-scans using `docDelta` without reconciling ZWNJ cleanup at the selection edge or overlapping Phase 1 intervals, and `findMathTypeFieldTargetsInRange` only suppresses field compaction when `known.start === sourceStart`.
4. **Word VBA Pass 1 / Pass 2 overlap (`addins/word/EqnTide.bas`):** Pass 1 (`InlineShapes`) and Pass 2 (`OMaths`) scan independently with no overlap check or nested `OMath` filtering.
5. **Rust MCE `Requires="mtype"` handling (`crates/eqntide/src/docx/flat_opc/batch_extract/containers.rs`):** `alternate_content_branch` picks `mc:Choice` blindly, diverging from Word/WPS when `Requires="mtype"` delegates display to `<mc:Fallback><m:oMath>`.

## Goals / Non-Goals

**Goals:**
- Replace table-cell and single-paragraph OMML lines cleanly in place with post-replacement verification that no source OMML remains in the replaced range.
- Guarantee every equation container converts at most once across WPS Writer, Word VBA, and Rust bulk extraction.
- Keep paragraph XML ordinal mapping strictly aligned with visible top-level host `OMaths`.

**Non-Goals:**
- Splitting selections that intentionally mix raw `$latex$` delimiters with existing equations into simultaneous two-way conversions in a single click (`hasDelimitedLatexCue` precedence stays intact unless changed later).

## Decisions

1. **Table-cell structural `\r` exclusion + explicit replacement check (`replacement.js`):**
   - Handle both Windows/mock separate trailing `\u0007` markers (`trimTrailingTableMarkers`, `pEnd < paragraph.End`) and Linux WPS atomic cell-end `\r\u0007` markers occupying a single range unit (`hasAtomicCellBreakAtEnd(doc, paragraph.Start, pEnd)` where `doc.Range(pEnd - 1, pEnd).Text` matches `/\r\u0007+$/`), uniformly setting `excludeFinalBreak = hadTrailingCr && (pEnd === origDocEnd || hadTableMarker) && pEnd > paragraph.Start + 1`. When `atomicCellBreak` is true, scan pre-mutation `OMaths` up to `targetEnd` (`omathScanEnd`) so `OMaths.Count` does not cross into the trailing cell-end marker, and check post-mutation `OMaths` up to `newTargetEnd` (`checkEnd`).
   - Clamp suffix verification explicitly to `doc.Range(newTargetEnd, Math.min(curEnd, newTargetEnd + 32))` instead of relying on `transaction.suffix.length` when the shifted cell/document end lies inside or near `\r\u0007`.
   - Record the expected remaining `OMaths` count in `[paragraph.Start, omathScanEnd]` (`preOmmlCount - expectedRemovedCount` clamped at 0), trim up to 2 extra trailing breaks before `newTargetEnd` when `excludeFinalBreak` holds (or preserve the paragraph break before subsequent paragraphs), fail the transaction if `hasUnexpectedParagraphBreak` detects a leftover line break or `InsertXML` did not reduce the span's `OMaths` count as expected, and let `withWriterMutation` roll back safely.
   - Alternative considered: Replacing individual `omath.Range.Text` directly. Rejected because WPS keeps equation editing context around `omath.Range` unless replaced at paragraph XML level (or stripped via XML), whereas fixing `excludeFinalBreak` + post-check preserves run formatting and handles grouped multi-OMML paragraphs uniformly.

2. **Top-level MCE-aware `<m:oMath>` traversal (`replacement.js`):**
   - Add `collectVisibleParagraphOmaths(root)` that stops recursion inside any matched `<m:oMath>` (skipping nested `<m:oMath>`) and handles `<mc:AlternateContent>` by choosing `<mc:Fallback>` when `<mc:Choice>` has an unrecognized `Requires` such as `mtype` (matching Word/WPS and Rust).
   - When removing one `<m:oMath>` from a multi-equation `<m:oMathPara>`, insert `<w:r>` cleanly relative to `<m:oMathPara>` (splitting or placing `<w:r>` outside `<m:oMathPara>`) so invalid `<m:oMathPara><w:r/></m:oMathPara>` is never emitted.

3. **Full `sourceEnd` bounds in WPS deduplication, replacement, and Phase 2 reconciliation (`extraction.js`, `equation_to_latex.js`):**
   - Deduplicate `findAllEquationTargetsInRange` intervals against effective bounds `[item.start, Math.max(item.end, item.sourceEnd || item.end)]` (`overlap` filter rather than `start >= truncatedEnd`). Also skip `findMathTypeFieldTargetsInRange` compaction whenever a known `InlineShape` already falls within `[sourceStart, sourceEnd]`.
   - Pass `item.sourceEnd || item.end` and `item.sourceRange` in `applySingleEquationEntry` -> `replaceEquationWithLatex` so Linux WPS (where `target.InlineShapes` is empty) replaces the whole field/shape span.
   - Clamp trailing ZWNJ cleanup in `applySingleEquationEntry` (`afterPos < selEnd`) or track ZWNJ delta so `transitionToPhase2` keeps `updatedRange` aligned with the original selection, and reconcile `nextTargets` against `phase2InitialTargets` offsets rather than admitting stray equations.

4. **Word VBA overlap & nested OMath deduplication (`addins/word/EqnTide.bas`):**
   - Track replaced/converted `(Start, End)` intervals from Pass 1 (`InlineShapes`) adjusted for net length deltas, or verify in Pass 2 (`OMaths`) that no `om` overlaps a converted Pass 1 span or a preceding parent `OMath` (`omList` nested filter).

5. **Rust `alternate_content_branch` MCE handling (`containers.rs`):**
   - Skip `mc:Choice` when its `Requires` attribute explicitly contains an unsupported custom namespace prefix such as `"mtype"`, falling back to `mc:Fallback`; continue selecting recognized `Requires` (e.g. `w14`) `mc:Choice` branches.

## Risks / Trade-offs

- [WPS Writer table cell `<w:p>` insertion may emit extra `\r` after trimming] → Check and delete at most 2 trailing breaks immediately preceding `\r\u0007` / `origDocEnd` while verifying surrounding prefix/suffix text and remaining `OMaths` count before committing.
- [Mock tests in `tests/wps/` previously omitted `\r\u0007` table-cell simulation in `replaceOmmlParagraphXml`] → Extend `tests/wps/test_wps_insertion.js` with dedicated table-cell `\r\u0007` mocks reproducing both the 2-line/3-line cell case and duplicate-insert failure prevention.
