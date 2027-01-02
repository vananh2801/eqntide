# bridge-runtime-security Specification

## Purpose

Defines local bridge HTTP/session compute contracts, add-in communication bounds, and bridge/parser security hardening.

## Requirements

### Requirement: Bounded concurrent in-flight HTTP streams in macros and add-ins
Office macros and WPS add-ins SHALL cap concurrent in-flight HTTP requests to the local bridge. Asynchronous JavaScript add-ins SHALL limit concurrent analysis requests (such as `POST /analyze/latex`) to `<= 8`, SHALL dispatch heavy batch conversion chunks (`POST /convert/snippets`) serially (`1` chunk in flight per action), and SHALL NOT use unbounded `Promise.all` loops. Synchronous VBA macros SHALL run sequentially (`1` in-flight request).

#### Scenario: Multi-textbox scan in WPS Slides caps concurrent analyze requests
- **WHEN** a user runs `Toggle LaTeX` across a presentation selection containing 30 textboxes with delimited LaTeX cues in WPS Slides
- **THEN** the add-in dispatches `POST /analyze/latex` through a bounded concurrency limiter with at most `8` requests in flight simultaneously
- **AND** remaining textboxes queue until active requests complete instead of saturating the host webview or triggering bridge HTTP 503 overload

#### Scenario: Batch snippet conversion dispatches chunks sequentially rather than fanning out all chunks at once
- **WHEN** a batch action in WPS Writer, WPS Slides, Word, or PowerPoint produces multiple conversion chunks
- **THEN** the add-in dispatches conversion chunks sequentially with bounded chunk sizes instead of opening parallel HTTP connections for every chunk or every individual equation

### Requirement: Multi-item add-in operations use size- and count-bounded batch endpoints
Multi-item macro and add-in workflows SHALL aggregate items into chunked requests to bulk bridge endpoints (`POST /convert/snippets` or `POST /convert/flat-opc-batch`) bounded by named item-count and payload-byte constants rather than issuing one HTTP call per item. Host chunk limits SHALL remain below the bridge's `MAX_BATCH_SNIPPETS` (`256`) and `MAX_BODY_BYTES` (`16 MiB`) ceilings.

#### Scenario: Cross-textbox or multi-formula toggle packs items into bounded chunks
- **WHEN** a user selects 100 LaTeX formulas across multiple paragraphs or textboxes and triggers `Toggle LaTeX`
- **THEN** the macro or add-in groups items across the selection into chunks respecting both the host's item-count cap (`<= 64` in Word/PowerPoint VBA, `<= 32` in WPS Slides JS, `<= 8` in WPS Writer JS) and byte-size cap (`<= 4 MiB` VBA, `<= 2 MiB` WPS Slides, `<= 1 MiB` WPS Writer)
- **AND** the total number of conversion HTTP round-trips scales as `ceil(N / chunk_size)` rather than `N`

#### Scenario: Oversized equation payload splits a chunk early by byte budget
- **WHEN** accumulating Flat OPC or OLE payloads into a batch chunk would exceed the host's configured byte budget before reaching the item-count cap
- **THEN** the add-in flushes the current chunk early and places the next item into a new chunk so no single request approaches or exceeds the bridge's `MAX_BODY_BYTES` limit

### Requirement: Local pre-filtering and per-action caching eliminate unnecessary bridge round-trips
Macros and add-ins SHALL pre-filter non-candidate text and shapes locally before invoking bridge HTTP endpoints, and SHALL cache action-scoped bridge metadata (auth token, bridge readiness, and `GET /target`) at most once per user click rather than querying inside per-item loops.

#### Scenario: Prose-only textboxes and ordinary images trigger zero bridge calls
- **WHEN** a user runs `Toggle LaTeX` on a selection containing prose paragraphs without LaTeX delimiters (`$`, `\[`, `\(`) and ordinary picture shapes
- **THEN** local cue checks and host shape classification filter out those non-candidates before any HTTP request is created
- **AND** the add-in sends zero `/analyze/latex` and zero `/convert/snippets` requests for those items

#### Scenario: Target mode and bridge token are fetched once per user click
- **WHEN** a user triggers a batch conversion over 50 equations in PowerPoint or WPS Slides
- **THEN** the add-in reads the auth token and queries `GET /target` at most once for the entire click and reuses the cached result across all items and chunks

### Requirement: Host COM and DOM extraction and replacement minimize per-item round-trips
Macros and add-ins SHALL minimize host COM/DOM serialization calls inside loops by reading spanning Flat OPC chunks where supported (delegating extraction to `POST /convert/flat-opc-batch` with safe per-item fallback) and executing DOM/COM replacements serially in bounded slices while releasing payload buffers promptly.

#### Scenario: Word bulk equation extraction reads one Flat OPC range per chunk with safe fallback
- **WHEN** Word converts a chunk of up to 64 `OMaths` or `InlineShapes` to LaTeX
- **THEN** the macro reads `Range.WordOpenXML` once across the spanning range and submits one `POST /convert/flat-opc-batch` request with `expected_count`
- **AND** if the serialized XML exceeds `MAX_FLAT_OPC_BATCH_BYTES` (`6 MiB`) or the bridge reports a count mismatch, the macro falls back cleanly to chunked per-item extraction without losing equations

#### Scenario: Batch DOM updates release buffers and yield between slices
- **WHEN** an asynchronous WPS add-in applies a batch of converted equations back into the document or slide
- **THEN** host DOM mutations run serially in bounded slices with event-loop yields (`setTimeout`) between slices, while VBA suppresses screen updates inside a single Undo record
- **AND** request XML and conversion response buffers are released as soon as each chunk or entry is applied

### Requirement: WPS Writer equation discovery and insertion use bounded host lookups
WPS Writer SHALL prefer complete local equation collections and use bounded fallback searches over healthy document-ordered collections. Host calls for a small selection SHALL scale with search probes and selected candidates rather than all document objects. Fresh equations SHALL remain discoverable without indexed InlineShapes, and optional formatting SHALL NOT require a full shape scan per insertion. Automated tests SHALL verify these host-call bounds.

#### Scenario: Complete local field discovery avoids repeated document scans
- **WHEN** a highlighted WPS Writer range exposes a local Fields collection whose entries are all verified selected equations
- **THEN** discovery reuses those targets without enumerating Document.Fields or Document.Content.Fields again for the same action
- **AND** each matching field and shape representation contributes only one equation target
- **AND** existing HTTP item, byte, concurrency, and DOM-yield bounds remain in force

#### Scenario: A small selection in a large document requires bounded host calls
- **WHEN** local collection fallback requires finding two selected equations among 2,000 document-ordered Fields, InlineShapes, or OMaths
- **THEN** discovery locates the candidate neighborhood through bounded search probes and visits candidates around the selected span instead of visiting all 2,000 objects
- **AND** XML for unrelated equations outside the selected bounds or story is not exported for conversion

#### Scenario: A valid missing-shape search does not restart as a full scan
- **WHEN** a bounded search of a healthy ordered shape collection finds no newly imported InlineShape at the insertion position
- **THEN** the add-in does not repeat the lookup as a full linear walk of that collection
- **AND** an already formatted successful import remains successful even if no shape handle is available

#### Scenario: Malformed host wrappers preserve safe fallback behavior
- **WHEN** a host collection probe throws or returns an invalid position while other equation objects remain valid
- **THEN** discovery may fall back safely rather than assuming a valid ordered search result
- **AND** it retains valid selected targets without converting unrelated content or inventing equation bounds

### Requirement: Future macro and add-in features must declare and verify communication bounds
Any new multi-item macro command, ribbon action, taskpane feature, or host add-in SHALL declare explicit named constants for chunk item count, chunk byte size, and max concurrent HTTP requests (where async), SHALL reuse bulk bridge endpoints instead of `O(N)` per-item HTTP round-trips, and SHALL include automated tests covering those bounds.

#### Scenario: New bulk add-in feature is reviewed against communication bounds
- **WHEN** a developer adds a new multi-equation command or host integration in `word-template/`, `powerpoint-template/`, `wps-addin/`, or `wps-slides-addin/`
- **THEN** the implementation declares explicit chunk-count, chunk-byte, and concurrency constants, batches bridge calls through bulk endpoints, caches action-scoped bridge metadata, and verifies those bounds in the add-in's automated test suite

#### Scenario: Single-item interactive actions remain O(1) bridge round-trips
- **WHEN** a user triggers a single-equation action such as Insert or Edit
- **THEN** the macro or add-in performs `O(1)` bridge calls for session creation and lookup without adding unbounded polling loops beyond bounded session long-polling

### Requirement: Add-ins compact Flat OPC XML before host parsing, signature hashing, and recovery retention
Office macros and WPS Writer add-ins SHALL strip bloated non-equation Flat OPC parts (such as styles, font tables, themes, numbering, settings, document properties, and custom XML) before parsing XML into a DOM tree, computing mutation or source signatures, inspecting selection pictures, or retaining failure recovery snapshots, and SHALL use bounded hashed signatures rather than embedding full base64 binary payloads inside recursive string concatenation.

#### Scenario: Mutation capture and shape inspection strip boilerplate Flat OPC parts before processing
- **WHEN** Word VBA or WPS Writer captures a mutation snapshot, classifies an ambiguous inline shape, or checks a selected picture on selection change
- **THEN** the add-in strips non-equation Flat OPC boilerplate parts before parsing XML or computing signatures
- **AND** equation core parts, relationships, OLE embeddings, and equation preview media remain intact for equivalence verification

#### Scenario: Word equation signature avoids full-base64 inlining and quadratic concatenation
- **WHEN** Word VBA computes a source signature for a MathType OLE or EMF equation
- **THEN** it hashes referenced binary streams into fixed-size digests instead of embedding raw base64 payloads into recursive string concatenation

### Requirement: Presentation text replacements capture uniform formatting runs
PowerPoint VBA and WPS Presentation JS add-ins SHALL capture and restore text formatting across delimited LaTeX spans by grouping contiguous characters with identical formatting into uniform runs rather than allocating per-character COM snapshots and property dictionaries.

#### Scenario: Long delimited LaTeX formula in PowerPoint or WPS Slides snapshots by run
- **WHEN** PowerPoint or WPS Presentation toggles a delimited LaTeX formula containing many identically formatted characters
- **THEN** the add-in captures formatting per uniform run rather than instantiating COM font/color/action snapshots for every individual character
- **AND** mixed-formatting spans within the formula still record and restore each distinct run boundary accurately on recovery

### Requirement: Add-ins release idle UI timers, transient DOM elements, and single-item request contexts
Add-ins SHALL stop polling timers and release idle task pane resources when batch actions finish or fail, SHALL remove dynamic token-loader `<script>` tags after load/error, SHALL reuse shared helper instances within an action, and SHALL bound every single-item conversion request with an explicit timeout.

#### Scenario: Token refresh and single-item Toggle TeX clean up after completion or timeout
- **WHEN** a WPS add-in refreshes `bridge-token.js` or runs a single-item `/convert/snippet` Toggle LaTeX request
- **THEN** the token loader removes its transient `<script>` node after `onload` or `onerror`
- **AND** the `/convert/snippet` request uses an explicit timeout so a stalled bridge cannot pin `g_currentAction` and host range wrappers indefinitely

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

### Requirement: Local HTTP bridge requires host, origin, and token validation
The local HTTP bridge SHALL require every incoming request to include a `Host` header resolving to a local loopback address (`127.0.0.1`, `localhost`, or `::1`), SHALL reject untrusted, `null`, or overly broad multi-tenant `Origin` headers while allowing loopback, `file://`, `wps-addon:`, and official HTTPS Office/WPS add-in hosts, and SHALL require a valid per-user token on all non-public endpoints (except `GET /health`, static add-in assets, and `OPTIONS` preflight).

#### Scenario: Missing Host header or DNS rebinding Host is rejected
- **WHEN** a client sends an HTTP/1.0 request with no `Host` header or a request with `Host: attacker.example:17890`
- **THEN** the bridge MUST reject the request with HTTP 403

#### Scenario: Untrusted or null Origin is rejected
- **WHEN** a browser page or sandboxed iframe sends a request with `Origin: null` or `Origin: https://evil.example` or `Origin: http://office.com`
- **THEN** the bridge MUST reject the request with HTTP 403 and MUST NOT emit wildcard `Access-Control-Allow-Origin: *`

#### Scenario: Broad non-addin multi-tenant subdomains are rejected while official hosts succeed
- **WHEN** a browser sends a request from `Origin: https://onedrive.live.com`, `Origin: https://www.microsoft.com`, or `Origin: https://share.kdocs.cn`
- **THEN** the bridge MUST reject the request with HTTP 403
- **AND WHEN** a client sends a request from `Origin: https://appsforoffice.microsoft.com`, `Origin: https://www.wps.cn`, `Origin: wps-addon://eqntide`, or `Origin: file://`
- **THEN** the bridge MUST accept the `Origin` header

#### Scenario: Unauthenticated API request is rejected while synchronized clients succeed
- **WHEN** a client calls `/session/open`, `/session/:id`, `/session/:id/update`, `/convert/snippet`, `/convert/flat-opc-batch`, or `/window/show` without a valid per-user token
- **THEN** the bridge MUST return HTTP 401
- **AND WHEN** the Desktop app, Word VBA template, or WPS JS Add-in supplies the current user's token
- **THEN** the bridge MUST accept the request and return normal conversion/session responses

### Requirement: Static add-in file serving enforces strict root containment
The bridge routes serving WPS add-in static assets (`/wps-addin/*` and `/wps-slides-addin/*`) SHALL only serve regular files strictly contained inside their respective resolved add-in directory, rejecting path traversal segments, drive prefixes, UNC paths, absolute paths, and percent-encoded traversal sequences.

#### Scenario: Windows drive-letter or traversal path is rejected
- **WHEN** a client requests `/wps-addin/C:/Windows/win.ini`, `/wps-addin/C:\Users\secret.txt`, or `/wps-addin/%2e%2e/Cargo.toml`
- **THEN** the bridge MUST return HTTP 404 (or 403) and MUST NOT read any file outside the `wps-addin` directory

#### Scenario: WPS Slides add-in traversal or secret path is rejected
- **WHEN** a client requests `/wps-slides-addin/%2e%2e/Cargo.toml` or `/wps-slides-addin/bridge-token.js`
- **THEN** the bridge MUST return HTTP 404 (or 403) and MUST NOT read any file outside the `wps-slides-addin` directory

### Requirement: Bridge eliminates arbitrary launcher execution and unsafe temporary file writes
The bridge SHALL NOT expose an arbitrary OS launcher endpoint (`/open/folder`), SHALL NOT write incoming equation payloads to fixed shared paths such as `/tmp/last_open_req.xml`, and SHALL validate session existence before writing any per-session temporary `.emf`, `.png`, or `.pptx` preview file.

#### Scenario: Removed launcher endpoint returns not found
- **WHEN** a client sends `POST /open/folder`
- **THEN** the bridge MUST return HTTP 404

#### Scenario: Session open does not create world-readable temp dumps
- **WHEN** a client calls `POST /session/open` with equation XML or LaTeX
- **THEN** the bridge MUST NOT write `/tmp/last_open_req.xml`

#### Scenario: Invalid session update does not write temp files
- **WHEN** a client calls `POST /session/nonexistent-id/update`
- **THEN** the bridge MUST reject the request with HTTP 404 without creating any `.emf`, `.png`, or `.pptx` file in the system temporary directory

### Requirement: Bridge removes HTTP document-mutation endpoint
The local HTTP bridge SHALL NOT expose `POST /convert/document` for mutating `.docx` files on disk over HTTP, while preserving in-process `.docx` validation and conversion services for `eqntide-cli` and `eqntide-desktop`.

#### Scenario: Removed document conversion route returns not found
- **WHEN** a client sends an authenticated request to `POST /convert/document`
- **THEN** the bridge MUST return HTTP 404 without reading or modifying any `.docx` file on disk

### Requirement: Bridge bounds request sizes, concurrency, wait timeouts, and stale state
The bridge SHALL enforce upper bounds on HTTP request body size, concurrent requests, and active stored sessions, a clamped maximum long-poll timeout, private per-user directory storage for session and snippet `.emf`, `.png`, and `.pptx` preview files rather than the shared root temporary directory, and periodic cleanup of expired sessions and preview files.

#### Scenario: Oversized HTTP body is rejected
- **WHEN** a client sends a request body exceeding the configured maximum size limit
- **THEN** the bridge MUST reject the request with HTTP 413 without allocating unbounded memory

#### Scenario: Active waiting session capacity is bounded
- **WHEN** an authenticated client calls `POST /session/open` while the session store already holds the maximum allowed number of active waiting sessions after evicting expired and completed entries
- **THEN** the bridge MUST reject the request with HTTP 503 before decoding the request payload or writing a diagnostic bundle, even for an in-limit payload that would otherwise return HTTP 422. Concurrent opens MUST still respect the 128-session limit at insertion

#### Scenario: Preview artifacts are isolated in a private per-user directory
- **WHEN** the bridge writes session or snippet `.emf`, `.png`, or `.pptx` preview files on Unix or Windows
- **THEN** the files MUST be written inside a per-user EqnTide preview directory (mode `0700` on Unix) rather than directly in the shared root `/tmp` directory

#### Scenario: Unix preview fallback is private before use
- **WHEN** local data storage is unavailable and a shared temporary directory supplies the preview path
- **THEN** the bridge MUST verify that the fallback directory itself is a real directory owned by the effective user and enforce mode `0700` before publishing or sweeping files. A symlink, non-directory, foreign owner, or permission-setting failure MUST abort the operation without modifying a symlink target

#### Scenario: Stale sessions and temporary EMF previews are cleaned up
- **WHEN** sessions expire past the retention window or are cancelled/removed
- **THEN** the session manager MUST evict stale entries and delete associated temporary `.emf` files

#### Scenario: Stale sessions and temporary PNG and PPTX previews are cleaned up
- **WHEN** sessions expire past the retention window or are cancelled/removed after rendering PNG or `.pptx` slide artifacts, or snippet temp files exceed the retention age
- **THEN** the bridge MUST delete associated temporary `.png` and `.pptx` session files and sweep expired `eqntide_snippet_*.{emf,png,pptx}` files

### Requirement: Desktop single-instance IPC isolates lock and socket per user
The desktop single-instance mechanism SHALL store its lock, endpoint metadata, IPC verification secret, inside the user's `0700` private local data directory rather than world-accessible abstract sockets or shared temp directories, SHALL place its Unix socket in that directory or a verified private short-path fallback, SHALL bound concurrent IPC reader workers and per-connection read timeouts, and SHALL validate incoming IPC launch messages before dispatching them.

#### Scenario: Forged or unauthenticated local IPC message is ignored
- **WHEN** an untrusted local process writes a launch argument list to the desktop IPC socket without the user's IPC secret
- **THEN** the running desktop instance MUST reject or ignore the message

#### Scenario: Unix IPC socket is filesystem-protected and slow connections cannot exhaust threads
- **WHEN** the primary desktop instance binds its IPC listener on Unix and idle local connections hold streams open without sending a newline
- **THEN** the listener socket MUST reside inside a verified user-owned `0700` directory and each connection MUST time out under a bounded worker limit without spawning unbounded OS threads

#### Scenario: Unix socket short-path fallback is private before bind
- **WHEN** the preferred socket path is too long and no usable runtime directory is available
- **THEN** Desktop MUST verify that the temporary fallback is a real directory owned by the effective user and enforce mode `0700` before removing an old socket or binding. A symlink, non-directory, foreign owner, or permission-setting failure MUST abort socket setup without modifying a symlink target

### Requirement: OLE CFB, DOCX ZIP, and layout/rendering pipelines enforce input bounds while preserving output compatibility
The OLE CFB reader SHALL validate header sector counts, mini-stream cutoffs, stream sizes, and FAT/DIFAT chain acyclicity; the DOCX package reader SHALL enforce per-entry and total decompressed size limits; and snippet/document entry points SHALL validate finite positive `font_pt` values. Generated OLE CFB, MTEF, EMF, and Flat OPC outputs for valid equations SHALL remain unchanged for Microsoft Word and MathType compatibility.

#### Scenario: Malformed OLE header cannot trigger OOM or infinite loop
- **WHEN** the OLE reader parses a compound file claiming an oversized `mini_cutoff`, stream size exceeding file bounds, or cyclic FAT/DIFAT chains
- **THEN** the reader MUST fail cleanly with `None`/error without allocating oversized buffers or hanging

#### Scenario: Compressed DOCX zip bomb is rejected
- **WHEN** the DOCX reader opens an archive whose uncompressed entry size or cumulative uncompressed size exceeds configured limits
- **THEN** the reader MUST return an error without exhausting system memory

#### Scenario: Generated MathType OLE equation remains readable by Word and MathType
- **WHEN** a valid equation is converted or inserted into Word via the updated VBA template or batch pipeline
- **THEN** the resulting OLE compound binary, embedded MTEF stream, and EMF preview MUST retain the exact MathType `Equation.DSMT4` structure

### Requirement: Bridge session synchronization recovers from poisoned locks without panicking
The local HTTP bridge session store SHALL tolerate poisoned synchronization locks without panicking or terminating active bridge request-handling threads, returning clean unavailable or error outcomes or recovering consistent session state across session lifecycle operations.

#### Scenario: Poisoned session lock does not crash the HTTP bridge
- **WHEN** a thread panics while holding an internal session synchronization lock and a subsequent client or editor invokes session open, lookup, update, cancel, wait, or stale-cleanup operations
- **THEN** the bridge MUST NOT panic across subsequent session requests and MUST continue serving valid HTTP responses or clean error states

### Requirement: XML and DOCX parsing dependencies comply with workspace security advisories and license policy
Workspace XML and OOXML container dependencies SHALL be free of unresolved security advisories and disallowed licenses under the repository's dependency audit checks while preserving bounded memory and linear-time attribute parsing guarantees.

#### Scenario: Dependency audit passes with adversarial XML and archive bounds intact
- **WHEN** the repository dependency security and license audit is executed and malformed XML start tags or oversized DOCX entries are parsed
- **THEN** the dependency audit MUST pass without unaddressed vulnerability failures and parsers MUST reject malformed or oversized inputs without panicking or quadratic CPU stalling

### Requirement: Bridge responses generate artifacts required by the requesting host
Snippet picture and PPTX OMML conversions SHALL generate their requested artifacts. Session responses SHALL include target mode, MathML, LaTeX, Flat OPC and OMML. Presentation MathType sessions SHALL include EMF and PNG paths. Document MathType sessions SHALL retain their legacy EMF output without requiring PNG. Document OMML sessions SHALL return their Flat OPC without creating PPTX files.

#### Scenario: Document MathType save exceeds the PNG size limit
- **WHEN** a document equation can be packaged as MathType Flat OPC but its raster preview exceeds the PNG size limit
- **THEN** the session update succeeds and returns the Flat OPC with its EMF
- **AND** PNG rendering and PNG file creation are skipped

#### Scenario: Document OMML save has no writable temporary directory
- **WHEN** a Word or WPS Writer session saves OMML while the temporary directory is unavailable
- **THEN** the update succeeds and the waiting client receives the Flat OPC
- **AND** no EMF, PNG or PPTX file is required

#### Scenario: Picture and PPTX OMML snippet conversions enforce validation and emit slide artifacts
- **WHEN** an authenticated client calls `POST /convert/snippet` with `to: "picture"` or `to: "pptx_omml"` and valid `font_pt`
- **THEN** `to: "picture"` returns HTTP 200 with `emf_path`, `png_path`, dimensions, `mathml`, and `latex`, and `to: "pptx_omml"` returns HTTP 200 with `pptx_path`, `omml`, `mathml`, and `latex`
- **AND** invalid `font_pt` returns HTTP 400 and unsupported OMML constructs in `pptx_omml` return HTTP 422

#### Scenario: A slide snippet contains a copyable inline equation
- **WHEN** the bridge generates a one-slide OMML presentation for insertion
- **THEN** the textbox paragraph contains an `a14:m` element with a direct `m:oMath` child so the add-in can copy the equation as inline rich text

### Requirement: Authenticated target sync exposes EqnTide Desktop's selected output mode
The bridge SHALL provide authenticated `GET /target` and `POST /target` endpoints storing the active target mode (`"mathtype"` or `"omml"`), seeded from persisted user settings on startup and synchronized by EqnTide Desktop so slide add-ins honor the user's choice.

#### Scenario: Authenticated target query and update enforce token auth and valid modes
- **WHEN** an authenticated client posts `{"target_mode":"omml"}` to `POST /target` and queries `GET /target`
- **THEN** `GET /target` returns `"omml"`, while unauthenticated requests return HTTP 401 and invalid mode values return HTTP 400

### Requirement: Centralized add-in compute and diagnostic routes enforce bridge auth and batch bounds
The `/analyze/latex`, `/convert/snippets`, and `/diagnostics/client-error` bridge endpoints SHALL enforce the same loopback `Host`, `Origin`, per-user `X-EqnTide-Token` authentication, and `MAX_BODY_BYTES` request-size limits as existing API routes, and `/convert/snippets` SHALL enforce a bounded maximum item count per request.

#### Scenario: Unauthenticated compute or diagnostic request is rejected
- **WHEN** a client calls `POST /analyze/latex`, `POST /convert/snippets`, or `POST /diagnostics/client-error` without a valid per-user bridge token
- **THEN** the bridge MUST reject the request with HTTP 401

#### Scenario: Oversized snippet batch count is rejected before parallel execution
- **WHEN** an authenticated client submits a `/convert/snippets` payload whose item count exceeds the configured per-request batch limit
- **THEN** the bridge MUST reject the request with HTTP 400 without spawning batch work or writing temporary preview files

### Requirement: Local HTTP bridge binds exclusively to loopback addresses
The HTTP bridge startup and CLI `--server` mode SHALL accept only loopback bind addresses (`127.0.0.0/8`, `::1`, or `localhost` resolving exclusively to loopback) and SHALL refuse non-loopback network interfaces over plaintext HTTP.

#### Scenario: Non-loopback bind address is rejected at startup
- **WHEN** a caller invokes `start_bridge_server` or `eqntide-cli --server` with `--host 0.0.0.0` or a LAN IP address such as `192.168.1.10`
- **THEN** bridge startup MUST fail with an explicit loopback-only error before binding a listening socket

#### Scenario: Loopback IPv4, IPv6, and localhost bind addresses succeed
- **WHEN** a caller starts the bridge on `127.0.0.1`, `[::1]`, or `localhost`
- **THEN** the bridge binds cleanly and serves local loopback clients

### Requirement: LaTeX and XML tree processing enforce nesting and linear-scan bounds
Desktop LaTeX validation, core LaTeX extension/script preprocessing, and XML document sanitization/serialization SHALL enforce explicit maximum nesting depths and linear-time delimiter scanning, and XML serialization SHALL neutralize comment (`--`) and processing-instruction (`?>`) terminators.

#### Scenario: Deeply nested braced or delimiter LaTeX fails cleanly without stack overflow
- **WHEN** a caller submits LaTeX containing more than 64 nested `{...}` groups, `\left...\right` pairs, `\begin...\end` environments, or chained `^`/`_` scripts to desktop validation, `/session/open`, or `/convert/snippet`
- **THEN** parsing MUST return a structured validation/parse error in bounded time without overflowing thread stacks or quadratic rescanning

#### Scenario: Desktop validates script chains independently
- **WHEN** a caller invokes `validate_desktop_latex` directly on otherwise valid superscript, subscript, or mixed script chains
- **THEN** the validator MUST accept depth 64 and return a validation error at depth 65 without relying on core preprocessing. Independent shallow chains in the same expression MUST be counted separately

#### Scenario: Deep XML baseline traversal and comment or PI payloads remain safe
- **WHEN** XML sanitization or serialization processes deeply nested elements or comment/processing-instruction nodes containing `--` or `?>`
- **THEN** traversal MUST stop cleanly at the configured depth bound and serialized output MUST NOT emit premature `-->` or `?>` markup terminators

#### Scenario: Serialization bounds programmatically constructed XML
- **WHEN** either `xml::to_string` or `xml::to_bytes` receives an Element tree built directly in Rust
- **THEN** the serializer MUST preserve elements through the configured depth of 256 and MUST stop descending before processing deeper elements, while emitting well-formed XML and preserving in-range siblings

### Requirement: DOCX entry count and metafile MTEF extraction enforce size caps
The DOCX package reader SHALL reject archives whose central-directory entry count exceeds `16,384` before allocating entry tables, and EMF/WMF MTEF extractors SHALL cap cumulative extracted `AppsMFCC` payload bytes at `4 MiB`.

#### Scenario: Central-directory entry bomb is rejected before allocation
- **WHEN** the DOCX reader opens or reads a ZIP archive declaring more than `16,384` entries
- **THEN** the reader MUST return an invalid-data error without pre-allocating oversized entry vectors

#### Scenario: Oversized multi-chunk metafile MTEF stream is rejected cleanly
- **WHEN** an EMF or WMF image contains repeated `AppsMFCC` comment chunks whose cumulative MTEF payload exceeds `4 MiB`
- **THEN** MTEF extraction MUST abort cleanly and return `None` without unbounded buffer growth

### Requirement: Bridge log and diagnostic outputs sanitize control sequences and equation content
The `POST /log` endpoint SHALL truncate log messages to at most `4,096` characters and strip ASCII/Unicode control and ANSI escape sequences before writing to `stderr` or logs, and `/session/open` SHALL NOT print raw user equation LaTeX strings to `stderr`.

#### Scenario: ANSI escape sequences in client log messages are neutralized
- **WHEN** an authenticated client posts a message containing ESC (`\x1b[31m`), carriage returns, or more than `4,096` characters to `POST /log`
- **THEN** the bridge MUST strip or replace control/escape characters and truncate the logged output before writing to `stderr`

#### Scenario: Opening an equation session does not dump equation LaTeX to stderr
- **WHEN** an authenticated client calls `POST /session/open` with a confidential equation payload
- **THEN** standard error output MUST record only bounded diagnostic metadata (such as payload length or status) without printing the decoded equation LaTeX text

### Requirement: Bridge desktop launcher resolves only verified absolute binary paths
When spawning the desktop UI process for `/session/open` or `/window/show`, the bridge SHALL execute only existing absolute executable paths from `EQNTIDE_DESKTOP_BIN`, the current executable's directory, or standard OS installation directories, and SHALL NOT search bare binary names in the current working directory or `PATH`.

#### Scenario: Untrusted binary in current working directory is never executed
- **WHEN** the bridge runs without a sibling desktop binary and an untrusted `eqntide-desktop` or `eqntide-desktop.exe` file exists in the process current working directory
- **THEN** `spawn_desktop_action` MUST ignore the working-directory file and attempt only verified absolute candidate paths

### Requirement: Host capability inspection enforces bridge authentication and verified system binary paths
The `GET /host/capabilities` endpoint SHALL enforce loopback `Host`/`Origin` and `X-EqnTide-Token` authentication and SHALL NOT expose host software details on `/health`. On Windows, registry probing SHALL invoke only the verified absolute `%SystemRoot%\System32\reg.exe` path with a hidden window and SHALL NOT search `PATH` or the current working directory.

#### Scenario: Unauthenticated host capability request is rejected
- **WHEN** a client requests `GET /host/capabilities` without a valid per-user `X-EqnTide-Token`
- **THEN** the bridge MUST reject the request with HTTP `401`

#### Scenario: Windows registry probe ignores untrusted binaries in working directory or PATH
- **WHEN** the bridge evaluates `mathtype_ole_installed` on Windows
- **THEN** it resolves `reg.exe` strictly under verified absolute `%SystemRoot%\System32\reg.exe` and never executes a `reg.exe` placed in the working directory or an untrusted `PATH` entry
