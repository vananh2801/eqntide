# Design

## Context

See `proposal.md` for motivation and scope.

Currently, all four add-ins delegate LaTeX delimiter, caret, and bare-formula scanning to `POST /analyze/latex`, implemented by `crates/eqntide/src/latex/scan.rs`. Three architectural gaps cause **Toggle LaTeX** to corrupt `\begin{tikzpicture}...\end{tikzpicture}` blocks:

1. `scan_delimited_latex` scans every `$...$`, `$$...$$`, `\(...\)`, and `\[...\]` regardless of whether it lies inside a `tikzpicture` environment.
2. `is_bare_latex` treats any `\begin{...}...\end{...}` block as a bare LaTeX formula, so selecting a `tikzpicture` block with zero delimited matches still falls back to bare-formula conversion.
3. Add-ins send only the highlighted slice (`selText`) for partial selections, and Word/WPS Writer send only the current paragraph (or non-empty contiguous paragraphs for display delimiters) for collapsed carets. When the user places the caret on or highlights `\node at (0,0) {$x^2$};` inside a multiline `tikzpicture` block, the bridge never sees the enclosing `\begin{tikzpicture}` / `\end{tikzpicture}` markers.

## Goals / Non-Goals

**Goals:**
- Exclude complete `\begin{tikzpicture}...\end{tikzpicture}` blocks (and only `tikzpicture`, not surrounding `\documentclass...\begin{document}...\end{document}` prose/math) from delimited LaTeX scanning and bare-formula detection.
- Prevent outer unclosed delimiters from pairing into or across a complete `tikzpicture` block without swallowing valid formulas that follow the block.
- Protect `Ctrl+A`, full-block selection, partial selection (including selections crossing into/out of a `tikzpicture` block), collapsed caret inside multiline `tikzpicture`, and floating `EqnTideTikZSource` boxes across Word, PowerPoint, WPS Writer, and WPS Presentation in a single `/analyze/latex` round-trip.
- Keep zero extra overhead when a story/text frame does not contain `\begin{tikzpicture}`, and leave **Toggle TikZ** (`analyze_tikz_spans`) completely unchanged.

**Non-Goals:**
- Changing caret-based Toggle LaTeX or Toggle TikZ ergonomics outside `tikzpicture` blocks.
- Excluding unclosed `\begin{tikzpicture}` blocks from delimited scanning (an incomplete tag must not disable Toggle LaTeX for the rest of a document).
- Excluding general non-TikZ LaTeX environments or full `\documentclass...\end{document}` documents outside `tikzpicture`.

## Decisions

### 1. Dedicated `tikzpicture`-only byte-span scanner shared in `crates/eqntide`
Extract a `pub(crate)` byte-span scanner `find_tikzpicture_byte_spans(text: &str) -> Vec<(usize, usize)>` (in `crates/eqntide/src/tikz/analyze.rs` or a focused helper beside it) that finds only complete `\begin{tikzpicture}...\end{tikzpicture}` spans:
- Fast path: return `Vec::new()` immediately if `!text.contains(r"\begin{tikzpicture}")`.
- Uses the same TeX lexing rules as `analyze_tikz_spans`: honors `%` comments terminated by `\r`, `\n`, or `\u{000B}`, escaped backslashes (`\\`, `\%`), nested `tikzpicture` depth (`picture_depth`), and prefix matching on `\begin{tikzpicture}` (which naturally covers `\begin{tikzpicture}[options]`).
- Ignores `\documentclass` / `\end{document}` so pasted full `.tex` documents keep all outer prose/math toggleable.
- Only emits spans when `picture_depth` returns to `0`, so unclosed `\begin{tikzpicture}` never suppresses later formulas.
- **Alternative considered**: Reusing `analyze_tikz_spans` directly. Rejected because `analyze_tikz_spans` promotes `\documentclass...\end{document}` containing a `tikzpicture` into one span, which would suppress regular math formulas when users paste an entire `.tex` document.

### 2. Exclusion + barrier semantics in `scan_delimited_latex`
In `crates/eqntide/src/latex/scan.rs`:
- Pass the sorted, non-overlapping TikZ byte spans into `TextScanIndex::build`:
  - Skip recording closing delimiters (`close_dollars`, `close_ddollars`, `close_brackets`, `close_parens`) whose byte position falls inside any TikZ span.
  - Maintain a `tikz_barrier_prefix` prefix-sum array that increments across TikZ span bytes (or span boundaries).
- In `scan_delimited_latex`'s main loop:
  - Track a cursor into the TikZ spans; whenever `pos` enters `[span_start, span_end)`, jump directly to `pos = span_end`, reset `backslashes = 0`, and continue.
- In `evaluate_candidate`:
  - If `index.tikz_barrier_prefix[close_start] != index.tikz_barrier_prefix[inner_start]`, return `CandidateOutcome::Rejected` (NOT `SkipSpan`). Returning `Rejected` ensures an unclosed `$` or `$$` before a `tikzpicture` advances only past itself and never consumes the opening delimiter of a valid formula after the `tikzpicture`.
- **Alternative considered**: Reusing `anchor_prefix` for TikZ barriers. Rejected because `anchor_prefix` returns `SkipSpan { next_pos: raw_end }` for `$`/`$$`, which would skip over the opening `$` of a valid formula after the TikZ block.

### 3. Bare-formula exclusion in `is_bare_latex`
- `is_bare_latex` returns `false` if `!find_tikzpicture_byte_spans(trimmed).is_empty()` or if `trimmed` contains `\begin{tikzpicture}` or `\end{tikzpicture}`.
- When selection window bounds are provided to `analyze_latex`, `is_bare_latex` evaluates only the selected slice AND returns `false` if `[selection_start_utf16, selection_end_utf16]` overlaps any complete `tikzpicture` span in the full `text` (covering selections of a single inner line such as `\node at (0,0) {\alpha};` or `x^2 + 1 = 0` inside a `tikzpicture`).

### 4. Backward-compatible selection window on `POST /analyze/latex`
Extend `AnalyzeLatexRequest` in both `crates/eqntide/src/latex/contracts.rs` and `crates/eqntide-bridge/src/protocol.rs` with:
- `selection_start_utf16: Option<usize>`
- `selection_end_utf16: Option<usize>`

Semantics:
- Both `None`: unchanged legacy behavior (`window = 0..total_utf16`).
- Exactly one `Some`, or `start > end`, or `end > total_utf16`: return `ServiceErrorKind::InvalidInput` (HTTP 400).
- Both `Some((win_start, win_end))`:
  - Compute `tikz_spans` over the full `text`.
  - Run `scan_delimited_latex` over the full `text` (with `tikz_spans` excluded), then retain only matches with `match.utf16_start >= win_start && match.utf16_end <= win_end`, shifting each retained match's `utf16_start` and `utf16_end` by `- win_start`.
  - Wait on `caret_utf16`: when `selection_start_utf16`/`selection_end_utf16` are provided alongside `caret_utf16`, define `caret_utf16` consistently in **selection-relative** UTF-16 coordinates (matching the shifted match offsets and matching how Word/WPS Writer already compute `caret_utf16` relative to `scope.Start`!), OR in full-text coordinates?
    - **Decision**: Define `caret_utf16` in the **same coordinate frame as returned matches**: relative to `selection_start_utf16` when window bounds are supplied (which reduces to relative to `0` when omitted). That way add-ins keep their exact existing `caret_utf16` computation (`caretPos - scope.Start`) and match-resolution offsets without extra translation bugs! Validate `caret_utf16` as usual against the shifted matches (`item.utf16_start <= caret && caret <= item.utf16_end`).
  - For `is_bare_latex`: slice `text` to the byte range corresponding to `[win_start, win_end]` (UTF-16 boundary check; if `win_start` or `win_end` splits a surrogate pair, return HTTP 400). Return `false` if any TikZ span overlaps `[win_start, win_end]` (using strict overlap `span_start < win_end && win_start < span_end`, or for empty window `win_start == win_end`, `false` because empty text is never bare LaTeX); otherwise evaluate `is_bare_latex(selected_slice)`.
- **Alternative considered**: Having every add-in make a separate `POST /analyze/tikz` call before `POST /analyze/latex` and mask ranges client-side. Rejected because it doubles HTTP round-trips, duplicates range-masking logic across VBA and JS in 4 hosts, and would diverge from `tikzpicture`-only rules (since `/analyze/tikz` includes `\documentclass...\end{document}`).

### 5. Four Add-in integrations with fast-path guard
- **Shared WPS JS (`addins/shared/wps/scripts/latex.js` -> synced to `wps-docs` and `wps-slides` via `scripts/sync_addin_shared.py`)**:
  - Extend `analyzeLatexRemote(text, options, callback)` to forward optional `selection_start_utf16` and `selection_end_utf16` in the JSON payload.
  - When checking `hasDelimitedLatexCue`, check only the selected slice (`text.slice(selection_start_utf16, selection_end_utf16)`) when window bounds are passed, so a selection containing no delimiters doesn't make an unnecessary bridge call just because another part of the story has `$`.
- **Word (`addins/word/EqnTide.bas`)**:
  - Extend `CallAnalyzeLatex` with optional `selectionStartUtf16 As Long = -1` and `selectionEndUtf16 As Long = -1` parameters.
  - In `ToggleLatexMacro` (delimited selection, caret, and `bare_check` paths): check the active story (`story.WholeStory`, `storyText = story.Text`). If `InStr(1, storyText, "\begin{tikzpicture}", vbBinaryCompare) > 0` and `scope` is a strict sub-range of `story` (and `Len(storyText)` is within a safe payload ceiling), pass `storyText` with `selectionStartUtf16 = Len(story[story.Start..scope.Start].Text)` and `selectionEndUtf16 = selectionStartUtf16 + Len(txt)` (computing `scope` UTF-16 offset carefully so it matches `txt`).
  - Fast path: if `storyText` has no `\begin{tikzpicture}`, send `txt` directly without window fields (identical to today).
  - Note on `bare_check` in Word: reuse the already-computed `isBareLatex` or pass the same story context + window bounds to `bare_check` so highlighting a bare-looking line inside `tikzpicture` (e.g., `x^2 + 1 = 0` or `\alpha`) is rejected as `is_bare_latex: false`.
- **WPS Writer (`addins/wps-docs/scripts/toggle.js`, `addins/wps-docs/scripts/document.js`)**:
  - Same fast-path pattern using `story = duplicateSourceRange(doc.Content)`:
    - In range selection (`ToggleLatex` Case 1) and `bare_check`: if `storyText.indexOf("\\begin{tikzpicture}") !== -1` and selection is a strict sub-range of `story`, pass `storyText` with `selection_start_utf16` / `selection_end_utf16`.
    - In collapsed caret (`detectEnclosingLatexAtCursor`): if `storyText.indexOf("\\begin{tikzpicture}") !== -1`, pass `storyText` with `selection_start_utf16` / `selection_end_utf16` covering `[pStart, pEnd]` and `caret_utf16: relPos` (already relative to `pStart`).
- **PowerPoint (`addins/powerpoint/EqnTide.bas`)**:
  - Extend `CallAnalyzeLatex` with optional `selectionStartUtf16 As Long = -1` and `selectionEndUtf16 As Long = -1`.
  - Caret mode (`atCaret = True`) ALREADY sends `fullTr.Text` (entire text frame) -> works automatically once `scan.rs` excludes `tikzpicture`.
  - Whole-shape mode (`ToggleSelectedShapes`) ALREADY sends `fullTr.Text` -> works automatically.
  - Partial text selection (`atCaret = False` in `ToggleTextRange`, both delimited and `bare_check`): if `InStr(1, fullTr.Text, "\begin{tikzpicture}", vbBinaryCompare) > 0`, pass `fullTr.Text` with `selectionStartUtf16 = selTr.Start - fullTr.Start` and `selectionEndUtf16 = selectionStartUtf16 + Len(selTr.Text)` (verified via prefix length `fullTr.Characters(1, ...)` or UTF-16 slice offset).
- **WPS Slides (`addins/wps-slides/scripts/toggle.js`)**:
  - Caret mode and whole-shape mode ALREADY send `fullText` -> work automatically.
  - Partial text selection (`type === PP_SELECTION_TEXT && text.length > 0`, both `delimited` and `bare_check`): if `fullText.indexOf("\\begin{tikzpicture}") !== -1`, pass `fullText` with `selection_start_utf16: text.start` and `selection_end_utf16: text.start + text.length` (keeping `scan.offset = text.start` so returned selection-relative offsets shift cleanly to `text.start + match.utf16_start`!).

## Risks / Trade-offs

- **[Risk] Very large Word/WPS Writer story exceeding bridge HTTP body limit when passing story context for a small selection** -> Mitigation: Check story length against the existing bridge payload budget (e.g., skip full-story context only if `story` exceeds the safe limit, or fall back gracefully rather than failing with HTTP 413; in practice typical `.docx` stories are well under the 10+ MB bridge limit, and `ToggleTikz` already sends `story.Text` to `/analyze/tikz`). Also check Word/WPS UTF-16 prefix computation when story contains inline objects (`\u0001`) by measuring `doc.Range(story.Start, scope.Start).Text.length` (WPS) / `Len(prefixRng.Text)` (Word) rather than raw COM `Start` subtraction, avoiding off-by-one drift across fields or CRLF.
- **[Risk] Divergent mock scanner in `tests/wps/test_display_toggle.js`** -> Mitigation: Update test mocks in `tests/wps/` so WPS unit tests exercise the new `selection_start_utf16`/`selection_end_utf16` payloads and TikZ exclusion accurately.
- **[Risk] Shared JS drift between `addins/shared/wps/scripts/latex.js` and `addins/wps-docs/` / `addins/wps-slides/`** -> Mitigation: Edit `addins/shared/wps/scripts/latex.js` and run `python3 scripts/sync_addin_shared.py` (and verify with the existing Python sync tests).
