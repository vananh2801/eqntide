# Spec Delta

## ADDED Requirements

### Requirement: Bridge LaTeX scanning excludes complete tikzpicture blocks and treats them as barriers
When scanning text via `POST /analyze/latex`, the bridge SHALL exclude all content inside complete `\begin{tikzpicture}...\end{tikzpicture}` blocks from `$...$`, `$$...$$`, `\(...\)`, and `\[...\]` matches, honoring nested blocks, `%` comments, and escaped backslashes. Each complete block SHALL also act as a delimiter barrier, while outer text and unclosed blocks remain scannable.

#### Scenario: Delimited formulas inside a complete tikzpicture block are ignored while outer formulas match
- **WHEN** an authenticated client posts text containing `$a$`, a `\begin{tikzpicture}...\end{tikzpicture}` block containing `$x^2$`, `$$y^2$$`, `\(z\)`, and `\[w\]`, and trailing `$b$` to `POST /analyze/latex`
- **THEN** the bridge returns HTTP 200 with matches only for `$a$` and `$b$`
- **AND** none of the delimited expressions inside the `tikzpicture` block are returned

#### Scenario: Pasted full TeX document excludes only complete tikzpicture blocks
- **WHEN** an authenticated client posts a complete `\documentclass...\begin{document}...\end{document}` document containing formulas before and after a `\begin{tikzpicture}...\end{tikzpicture}` block to `POST /analyze/latex`
- **THEN** the bridge returns matches for the formulas outside `tikzpicture`
- **AND** skips only formulas inside the complete `tikzpicture` block

#### Scenario: Stray outer delimiter does not pair across a tikzpicture block
- **WHEN** an authenticated client posts `Price $5 \begin{tikzpicture}\node {$x^2$};\end{tikzpicture} and $b$` to `POST /analyze/latex`
- **THEN** the stray `$5` before `tikzpicture` is rejected without pairing into or across the `tikzpicture` block
- **AND** `$b$` after `tikzpicture` still matches with exact UTF-16 offsets

#### Scenario: Unclosed tikzpicture does not suppress delimited formulas
- **WHEN** an authenticated client posts text containing an unclosed `\begin{tikzpicture}` followed by `$a$` to `POST /analyze/latex`
- **THEN** the bridge still returns the match for `$a$`

#### Scenario: Comments and escaped backslashes inside tikzpicture preserve block boundaries
- **WHEN** an authenticated client posts a `tikzpicture` block containing `% \end{tikzpicture}` in a comment or an escaped `\\begin{tikzpicture}` outside a block
- **THEN** the scanner respects TeX comments and backslash parity when determining complete `tikzpicture` boundaries

### Requirement: Bare-formula classification rejects tikzpicture regions and markers
When evaluating `is_bare_latex` in `POST /analyze/latex`, the bridge SHALL return `false` whenever the evaluated text overlaps or contains a complete `tikzpicture` block or contains `\begin{tikzpicture}` or `\end{tikzpicture}` markers.

#### Scenario: Selecting a complete or partial tikzpicture block is not classified as bare LaTeX
- **WHEN** an authenticated client posts `\begin{tikzpicture}\draw (0,0) -- (1,1);\end{tikzpicture}` or a partial slice containing `\begin{tikzpicture}` or `\end{tikzpicture}` to `POST /analyze/latex`
- **THEN** the bridge returns `is_bare_latex: false` and an empty `matches` list

### Requirement: Bridge LaTeX analysis supports optional selection window bounds over surrounding context
`POST /analyze/latex` SHALL accept optional `selection_start_utf16` and `selection_end_utf16` offsets. When provided as a valid UTF-16 range within `text`, the bridge SHALL exclude complete `tikzpicture` blocks across `text`, return only outer matches inside the window with offsets relative to `selection_start_utf16`, match `caret_utf16` relatively, and set `is_bare_latex: false` if the window overlaps a block. Invalid bounds SHALL return HTTP 400.

#### Scenario: Partial selection inside a tikzpicture block returns no matches and is not bare LaTeX
- **WHEN** an authenticated client posts a full story containing `\begin{tikzpicture}\n\node at (0,0) {$x^2$};\n\end{tikzpicture}` with `selection_start_utf16` and `selection_end_utf16` covering only `\node at (0,0) {$x^2$};`
- **THEN** the bridge returns HTTP 200 with an empty `matches` list and `is_bare_latex: false`

#### Scenario: Partial selection crossing into a tikzpicture block returns only outer matches with selection-relative offsets
- **WHEN** an authenticated client posts `Before $a$\n\begin{tikzpicture}\n\node {$x^2$};\n\end{tikzpicture}` with `selection_start_utf16` and `selection_end_utf16` covering `Before $a$\n\begin{tikzpicture}\n\node {$x^2$};`
- **THEN** the bridge returns HTTP 200 containing only `$a$` with `utf16_start` and `utf16_end` relative to `selection_start_utf16`
- **AND** `$x^2$` inside the incomplete selected half of the `tikzpicture` block is excluded

#### Scenario: Caret inside a scoped paragraph within a tikzpicture block returns no enclosing match
- **WHEN** an authenticated client posts a full story containing a multiline `tikzpicture` block with `mode: "caret"`, `selection_start_utf16`/`selection_end_utf16` covering the middle paragraph `\node at (0,0) {$x^2$};`, and `caret_utf16` inside `$x^2$`
- **THEN** the bridge returns HTTP 200 with an empty `matches` list and `enclosing_index: null`

#### Scenario: Invalid selection window bounds are rejected with HTTP 400
- **WHEN** an authenticated client posts `POST /analyze/latex` with only `selection_start_utf16` (without `selection_end_utf16`), `selection_start_utf16 > selection_end_utf16`, or `selection_end_utf16` exceeding the UTF-16 length of `text`
- **THEN** the bridge returns HTTP 400
