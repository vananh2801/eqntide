# Design

## Context

See `proposal.md` for motivation and scope.

Today, `/analyze/latex` (`crates/eqntide/src/latex/scan.rs`) already scans all four delimiter pairs (`$...$`, `\(...\)`, `$$...$$`, `\[...\]`), allows single line breaks inside display delimiters while rejecting blank lines and table-cell markers (`\u0007`), and returns `delimiter` on every match. However:

1. **LaTeX -> MathType**: Word (`addins/word/EqnTide.bas`) stores `LatexMatchSpan.Delimiter` and WPS Writer (`addins/wps-docs/scripts/latex.js`) computes `isDisplay`, but neither host uses that flag when inserting MathType equations. Both always insert inline, and collapsed-caret detection only reads `Paragraphs(1).Range`, missing multi-paragraph `$$...$$` / `\[...\]` blocks.
2. **Equation -> LaTeX**: Both hosts already emit `$$...$$` for native display OMML (`IsWordDisplayOMath` / `isDisplayOmml`), but both hardcode `$...$` for every MathType equation. Furthermore, removing `<m:oMathPara>` during OMML -> LaTeX drops Word/WPS's implicit display centering when the enclosing paragraph has default left alignment.

Existing mutation-safety (`withWriterMutation`, `WordMutationSnapshot`), descending-order batch application, Word `UndoRecord` grouping, and continuation-font restoration must remain intact.

## Goals / Non-Goals

**Goals:**
- Provide symmetrical inline vs. centerline Toggle LaTeX behavior across Microsoft Word VBA and WPS Writer JS.
- Handle single-caret, single-selection, and multi-chunk batch toggles in both directions, including mixed inline + display paragraphs, adjacent display formulas, table cells, and end-of-document ranges.
- Keep all host layout decisions deterministic and verifiable by automated tests (`tests/wps/` and `tests/python/test_word_ribbon.py`).

**Non-Goals:**
- No changes to PowerPoint VBA or WPS Slides (floating picture equations).
- No changes to MathType MTEF rendering style (`MathContext::DISPLAY` is already the default math renderer style).
- No creation of custom Word `MTDisplayEquation` tab-stop styles; standard centered paragraph formatting (`Alignment = Center`, zeroed first-line indent) is used, while existing `MTDisplayEquation` paragraphs are recognized on read.

## Decisions

### 1. Propagate `isDisplay` end-to-end from `/analyze/latex` without changing bridge APIs

`POST /analyze/latex` already returns `delimiter` (`"$$"` and `"\\["` for display; `"$"` and `"\\("` for inline). No Rust bridge schema changes are needed.

- **Word VBA**: Add helper `IsDisplayLatexDelimiter(ByVal delim As String) As Boolean` (`delim = "$$" Or delim = "\["`). Carry a parallel `chunkIsDisplay() As Boolean` array into `FlushWordLatexBatch` and `TryInsertWordPackage` / `InsertFlatOpcInline`.
- **WPS Writer**: Preserve `isDisplay` in `detectEnclosingLatexAtCursor` (single-caret path) and pass `match.isDisplay` into `insertMathTypeAtDocRange` (single and batch paths). Bare LaTeX remains `isDisplay: false`.

*Alternative considered*: Re-parsing raw strings inside VBA/JS for `$$` / `\[`. Rejected because `/analyze/latex` already normalizes delimiter semantics and escape parity.

### 2. Bounded multi-paragraph expansion for collapsed-caret scanning

When the selection is collapsed (caret mode) and the current paragraph does not already contain a complete enclosing match (or starts/sits inside an unclosed display block):

- Expand a candidate scan range backward and forward across contiguous non-empty paragraphs within the **same story** and **same table cell** (verify `Information(wdWithInTable)` / cell identity in Word, and stop before any `\u0007` cell boundary or story mismatch in WPS Writer).
- Stop immediately at any blank/whitespace-only paragraph (matching `scan.rs`'s double-break rejection) and cap total expanded UTF-16 length to `MAX_LATEX_SPAN` (2000).
- Compute `caret_utf16` relative to the expanded scan range start and call `/analyze/latex` with `mode: "caret"`.
- If a match encloses the caret, resolve its exact document range `[rStart..rEnd]` inside the expanded scope and preserve `isDisplay`.

*Alternative considered*: Scanning the entire document on caret click. Rejected due to performance and bridge payload limits on long documents.

### 3. Paragraph splitting and centering for display LaTeX -> MathType

Because both Word and WPS Writer apply batch matches in **descending offset order** (from end of selection toward start), splitting a paragraph at match `i` only shifts offsets strictly after match `i`, leaving earlier matches `0..i-1` valid without re-scanning.

For a display match at `[matchStart..matchEnd]`:

1. **Inspect enclosing paragraph boundaries**:
   - Determine `firstPara` (containing `matchStart`) and `lastPara` (containing `matchEnd`, same as `firstPara` for single-paragraph matches, different for multi-paragraph `$$\r...\r$$`).
   - Compute `paraContentStart = firstPara.Start` and `paraContentEnd = trimTrailingBreaks(lastPara.End)` (excluding trailing `\r`, `\n`, and table cell marker `\u0007`).
   - Inspect `beforeRange = [paraContentStart..matchStart]` and `afterRange = [matchEnd..paraContentEnd]`.
   - `hasBeforeContent`: true if `beforeRange` contains any non-horizontal-whitespace character (ignoring `' '`, `'\t'`, `'\u00A0'`, `'\u200C'`) or any inline shape / OMML / field object.
   - `hasAfterContent`: same check on `afterRange`.
2. **Capture original prose paragraph format** (`Alignment`, `FirstLineIndent`, `CharacterUnitFirstLineIndent` when available, `LeftIndent`, `RightIndent`) from `firstPara` before mutating.
3. **Determine exact replacement span**:
   - Expand `replaceStart` backward over horizontal spaces/tabs in `beforeRange` (up to `paraContentStart` if `!hasBeforeContent`, or just the whitespace immediately preceding `matchStart` if `hasBeforeContent`).
   - Expand `replaceEnd` forward over horizontal spaces/tabs in `afterRange` (up to `paraContentEnd` if `!hasAfterContent`, or just the whitespace immediately following `matchEnd` if `hasAfterContent`).
4. **Apply split + MathType insertion + centering atomically within the mutation boundary**:
   - **Word VBA**: Inside the active `UndoRecord` and `WordMutationSnapshot` (capturing the full affected span `[replaceStart..replaceEnd]` plus original paragraph format):
     - Insert `\r` after `replaceEnd` if `hasAfterContent`, and restore the captured prose paragraph format on the new trailing paragraph.
     - Insert `\r` before `replaceStart` if `hasBeforeContent` (shifting the equation insertion position by `+1`).
     - Insert the Flat OPC MathType package at the equation span using `InsertFlatOpcInline`.
     - Format the equation's paragraph: `Alignment = wdAlignParagraphCenter (1)`, `FirstLineIndent = 0`, and (guarded by `On Error Resume Next`) `CharacterUnitFirstLineIndent = 0`.
     - On error, `FailWordMutation` restores original text/XML and re-applies the captured paragraph format.
   - **WPS Writer**:
     - Perform the split + `InsertXML` + paragraph centering inside a single `withWriterMutation` transaction scoped to `[replaceStart..replaceEnd]` (capturing paragraph formatting alongside the range snapshot so rollback restores both the unsplit content and original alignment/indent on any failure).
     - After `InsertXML` commits and strips any extra imported breaks, apply `Alignment = 1` (`wdAlignParagraphCenter`), `FirstLineIndent = 0`, and guarded `CharacterUnitFirstLineIndent = 0` on the equation paragraph, and restore the captured prose format on the trailing split paragraph if `hasAfterContent`.
     - Keep `expectedEnd = getDocEnd(doc)` updated after each batch item so subsequent items in `runLatexToMathTypeBatch` pass document-integrity checks.
   - **Continuation font**: For single-item toggles, capture continuation font from the original formula range before splitting and restore caret formatting right after the inserted equation.

*Alternative considered*: Embedding `<w:pPr><w:jc w:val="center"/></w:pPr>` inside the generated Flat OPC XML. Rejected because `InsertXML` merges `<w:pPr>` inconsistently between Word and WPS Writer when inserting into an existing paragraph (and cannot split surrounding prose cleanly without host range operations).

### 4. Centerline classification for MathType and OMML -> LaTeX

Define a shared semantic predicate implemented in both Word (`IsWordCenterlineEquation`) and WPS Writer (`isWriterCenterlineEquation`):

1. If the equation is a native display OMML (`IsWordDisplayOMath` / `isDisplayOmml`), return `true`.
2. Otherwise, check whether the equation is **standalone** in its paragraph:
   - Let `para = eqRange.Paragraphs(1).Range`, `paraContentEnd = trimTrailingBreaks(para.End)`.
   - Inspect prefix `[para.Start .. eqStart]` and suffix `[eqEnd .. paraContentEnd]` separately (using full effective bounds `[start .. sourceEnd]` for MathType OLE/EMBED fields so visible field codes inside the equation span never look like prose!).
   - Verify neither prefix nor suffix contains visible non-whitespace text (strip `' '`, `'\t'`, `'\u00A0'`, `'\u200C'`, `'\r'`, `'\n'`, `'\u0007'`) and neither contains another `InlineShape`, `OMath`, or `Field`.
3. If standalone, return `true` if **either**:
   - `para.ParagraphFormat.Alignment == 1` (`wdAlignParagraphCenter`), **OR**
   - `para.Style` name (case-insensitive) equals `"MTDisplayEquation"`.
4. Otherwise return `false` (`$...$`).

*Important subtlety in Word `CallConvertFlatOpcBatch` bulk path*: In Word's bulk `InlineShapes` pass (`EqnTide.bas:810`), we already have `shapeRange` (validated from `shpSources(shpChunkIdx)`) right before calling `TryReplaceWordRange`. Calling `IsWordCenterlineEquation(shapeRange)` on `shapeRange` (and similarly in `FlushWordShapeBatch` line 1577) ensures BOTH bulk and chunked MathType -> LaTeX paths use identical classification!

*Important subtlety in WPS Writer Phase 1 / Phase 2*: Evaluate `isDisplay` for MathType targets during discovery (`findAllEquationTargetsInRange` / `findMathTypeFieldTargetsInRange` / single-caret path) AND keep it accurate after Phase 1 mutations when reconciling Phase 2 OMML targets.

### 5. Preserving centered paragraph alignment on centerline -> `$$...$$`

When a centerline equation (MathType or display OMML) is converted to `$$...$$`:

- **Word VBA**:
  - For MathType -> `$$...$$`: the paragraph is already centered (or `MTDisplayEquation`); explicitly ensure `Alignment = wdAlignParagraphCenter` and `FirstLineIndent = 0` after replacement if it was classified centerline.
  - For display OMML -> `$$...$$`: after `nativeMath.Remove` and `target.Text = "$$...$$"`, explicitly set `verify.Paragraphs(1).Format.Alignment = wdAlignParagraphCenter` (and `FirstLineIndent = 0`, `CharacterUnitFirstLineIndent = 0`) because removing `oMathPara` can otherwise drop implicit centering back to left alignment.
- **WPS Writer**:
  - In `ommlPackageToPlainText`, when a display `<m:oMathPara>` is replaced by `$$...$$` and it is the sole content of its `<w:p>`, ensure `<w:pPr>` contains `<w:jc w:val="center"/>` (updating/inserting `<w:jc>` without stripping other `<w:pPr>` properties) AND zero `<w:ind w:firstLine="0" w:firstLineChars="0"/>` if present; additionally apply `ParagraphFormat.Alignment = 1` / `FirstLineIndent = 0` best-effort after replacement for both OMML and MathType centerline conversions.

## Risks / Trade-offs

- **[Risk] WPS Writer `CharacterUnitFirstLineIndent` overriding `FirstLineIndent`** -> Mitigation: Reset both `FirstLineIndent = 0` and `CharacterUnitFirstLineIndent = 0` inside guarded `try/catch` / `On Error Resume Next` blocks.
- **[Risk] Splitting paragraphs inside `withWriterMutation` breaks naive prefix/suffix rollback if paragraph boundaries move** -> Mitigation: Capture `replaceStart..replaceEnd` boundaries strictly inside the paragraph's text (so `prefix` before `replaceStart` and `suffix` after `replaceEnd` stay intact outside the mutated span), plus capture original paragraph alignment/indent so `restoreWriterMutation` restores both text/XML and paragraph formatting cleanly.
- **[Risk] Adjacent display formulas (`$$a$$ $$b$$`) creating an empty paragraph between them when splitting** -> Mitigation: Because batch processing runs descending, splitting before `$$b$$` trims the space between `$$a$$` and `$$b$$`; when `$$a$$` is subsequently processed, `afterRange` in paragraph 1 is empty (`!hasAfterContent`), so no second split occurs.
- **[Risk] Field codes visible (`ShowFieldCodes = True`) causing MathType standalone check to see `EMBED Equation.DSMT4` as prose** -> Mitigation: Always check only `[para.Start .. eqStart]` and `[eqEnd .. paraContentEnd]` using the equation's full effective span (`sourceEnd`), never the text inside the equation span itself.
- **[Risk] Word `EqnTide.dotm` drifting out of sync with `EqnTide.bas` or missing `Option Explicit` constants** -> Mitigation: Declare `wdAlignParagraphCenter = 1` (and any other Word constants) explicitly at the top of `EqnTide.bas`, rebuild `EqnTide.dotm` via `python3 addins/word/build_dotm.py`, and verify with `tests/python/test_word_ribbon.py`.
