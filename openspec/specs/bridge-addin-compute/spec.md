# bridge-addin-compute Specification

## Purpose

Centralizes Office and WPS add-in equation computation in the local Rust HTTP bridge, providing UTF-16-aware LaTeX scanning, parallel batch snippet conversion, action/session correlation metadata, and unified client-side error ingestion.

## Requirements

### Requirement: Bridge LaTeX scanning returns UTF-16 offsets and bare-formula classification
The local HTTP bridge SHALL expose an authenticated `POST /analyze/latex` endpoint that scans supplied text for valid delimited LaTeX formulas (`$...$`, `$$...$$`, `\[...\]`, `\(...\)`), honors escaped `\$` parity, supports optional caret-enclosing lookup and bare-formula detection, and returns UTF-16 code-unit start/end offsets alongside stripped LaTeX content.

#### Scenario: Escaped dollars and Unicode text yield accurate UTF-16 offsets
- **WHEN** an authenticated client posts Vietnamese text containing escaped dollars and delimited formulas (such as `Giá \$5, công thức $x+1$ và \[y^2\]`) to `POST /analyze/latex`
- **THEN** the bridge returns HTTP 200 with matches only for `$x+1$` and `\[y^2\]`
- **AND** each match reports exact UTF-16 code-unit `utf16_start` and `utf16_end` offsets matching Word, PowerPoint, and JavaScript string indexing

#### Scenario: Caret lookup locates only the enclosing formula
- **WHEN** an authenticated client posts text with multiple formulas and a `caret_utf16` index positioned inside the second formula
- **THEN** the bridge identifies the enclosing formula match rather than unrelated formulas elsewhere in the paragraph

#### Scenario: Cross-paragraph prose and control characters are rejected
- **WHEN** an authenticated client posts text containing object-anchor characters (`\u0001`, `\uFFFC`, `\u0007`), empty delimiters, double line breaks, or prose exceeding delimiter limits
- **THEN** the bridge excludes invalid spans from matches and classifies multi-paragraph prose as not a bare LaTeX formula

### Requirement: Bridge parallel batch snippet conversion preserves order and isolates per-item errors
The local HTTP bridge SHALL expose an authenticated `POST /convert/snippets` endpoint that converts a batch of equation snippets in parallel, returns results in the caller's exact input order with aggregate `found`, `converted`, `skipped`, and `errors` counts, and isolates per-item `400`/`422`/`500` failures so valid items still succeed.

#### Scenario: Mixed valid and unsupported formulas convert in parallel with deterministic order
- **WHEN** an authenticated client posts a batch of valid and unsupported formulas to `POST /convert/snippets` with an `action_id` and `source_app`
- **THEN** the bridge converts valid items in parallel, returns HTTP 200 with per-item results in original index order, marks unsupported items with `status: 422` and an error message without aborting valid items, and reports accurate summary counts

#### Scenario: Empty or malformed batch request is rejected cleanly
- **WHEN** an authenticated client posts invalid JSON or an empty batch payload to `POST /convert/snippets`
- **THEN** the bridge returns HTTP 400 without panicking or creating temporary preview files

### Requirement: Bridge requests carry backward-compatible action and operation metadata
The bridge endpoints `/convert/snippet`, `/convert`, `/convert/snippets`, `/session/open`, and `/session/:id/update` SHALL accept optional `action_id`, `source_app`, and `operation` metadata, defaulting cleanly when omitted by legacy add-ins and inferring `insert` versus `edit` on `/session/open` from whether initial equation data is empty.

#### Scenario: Legacy add-in request without new metadata fields continues to succeed
- **WHEN** an older add-in calls `POST /convert/snippet` or `POST /session/open` without `action_id` or `operation`
- **THEN** the bridge accepts the request with default metadata and preserves the existing response schema

#### Scenario: Session open tracks inferred operation for subsequent update calls
- **WHEN** a client calls `POST /session/open` with non-empty equation data and later posts to `POST /session/:id/update`
- **THEN** the bridge associates the session with the `edit` operation (or `insert` when initial data is empty) across its lifecycle

### Requirement: Bridge ingests structured client-side add-in errors
The local HTTP bridge SHALL expose an authenticated `POST /diagnostics/client-error` endpoint accepting structured host-side error reports (`action_id` or `session_id`, `source_app`, `operation`, `stage`, `message`, and optional payload metadata) so host COM/JS failures enter the same centralized pipeline as server-side conversion errors.

#### Scenario: Host add-in submits a client-side insertion or COM failure
- **WHEN** an authenticated add-in posts a structured error payload to `POST /diagnostics/client-error`
- **THEN** the bridge validates the payload, records the diagnostic event under the supplied action or session correlation metadata, and returns HTTP 200

### Requirement: Bridge releases completed Ready session payloads promptly
The local HTTP bridge SHALL release or evict heavy equation payloads (`flat_opc`, `omml`, `mathml`, and artifact paths) stored in `SessionState::Ready` entries promptly after delivery acknowledgment or a short post-ready grace period, rather than retaining completed session payloads for the full active waiting-session TTL.

#### Scenario: Acknowledged or completed editing session frees its payload immediately
- **WHEN** an add-in finishes applying a `Ready` editing session and acknowledges or closes the session (or the short post-delivery grace period expires)
- **THEN** the bridge removes the completed session or clears its heavy `flat_opc` and `omml` payloads from memory
- **AND** active `Waiting` sessions remain retained up to the waiting-session TTL so slow user edits are never dropped prematurely

#### Scenario: Transient disconnect during wait delivery remains recoverable within grace window
- **WHEN** `/session/:id/wait` returns a `Ready` payload and the client has not yet acknowledged receipt
- **THEN** the `Ready` session remains available for a brief post-delivery grace window before automatic eviction

### Requirement: Bulk Flat OPC extraction matches host AlternateContent visibility
When extracting equations in bulk from Flat OPC `<pkg:package>` payloads (`OMaths` or `InlineShapes`), the converter SHALL honor `mc:AlternateContent` fallback semantics for custom unrecognized `Requires` tokens such as `Requires="mtype"` so the extracted container list matches the equations rendered by Word and WPS Writer.

#### Scenario: Dual MathType and OMML AlternateContent extracts as rendered OMML when Choice requires mtype
- **WHEN** a Flat OPC range contains an `<mc:AlternateContent>` element whose `<mc:Choice>` specifies `Requires="mtype"` (embedding an `<o:OLEObject>`) and whose `<mc:Fallback>` contains an `<m:oMath>`
- **THEN** `FlatOpcTargetKind::OMaths` extracts the `<m:oMath>` from `<mc:Fallback>` while `FlatOpcTargetKind::InlineShapes` does not falsely count the hidden `Requires="mtype"` choice branch
- **AND** standard recognized `<mc:Choice Requires="w14">` elements continue to prefer `<mc:Choice>`

### Requirement: Atomic single-snapshot session status reads and typed PPTX packaging errors
Bridge `GET /session/:id` responses SHALL read all session fields from one consistent snapshot under a single lock acquisition, and PPTX packaging ZIP write failures in the engine SHALL propagate as structured ZIP errors rather than XML parse errors.

#### Scenario: Session status endpoint reads a consistent snapshot
- **WHEN** a client requests `GET /session/:id` while another thread updates or completes that session
- **THEN** the response reflects one coherent session snapshot (state, metadata, source app, operation, and action ID) from a single lock acquisition while preserving the existing HTTP JSON contract

#### Scenario: PPTX archive write failure reports a ZIP error category
- **WHEN** generating an OMML PPTX snippet encounters an archive write failure
- **THEN** the engine returns a ZIP error variant rather than wrapping it as an XML error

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
