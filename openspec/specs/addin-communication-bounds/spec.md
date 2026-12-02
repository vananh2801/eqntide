# addin-communication-bounds Specification

## Purpose

Defines mandatory communication budgets and concurrency ceilings for all Microsoft Office VBA macros (`word-template/`, `powerpoint-template/`), WPS Office JavaScript add-ins (`wps-addin/`, `wps-slides-addin/`), and future host add-in features. These bounds prevent `O(N)` host-to-bridge HTTP fan-out, unbounded concurrent XHR streams, redundant metadata round-trips, and excessive host COM/DOM serialization calls.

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

### Requirement: Future macro and add-in features must declare and verify communication bounds
Any new multi-item macro command, ribbon action, taskpane feature, or host add-in SHALL declare explicit named constants for chunk item count, chunk byte size, and max concurrent HTTP requests (where async), SHALL reuse bulk bridge endpoints instead of `O(N)` per-item HTTP round-trips, and SHALL include automated tests covering those bounds.

#### Scenario: New bulk add-in feature is reviewed against communication bounds
- **WHEN** a developer adds a new multi-equation command or host integration in `word-template/`, `powerpoint-template/`, `wps-addin/`, or `wps-slides-addin/`
- **THEN** the implementation declares explicit chunk-count, chunk-byte, and concurrency constants, batches bridge calls through bulk endpoints, caches action-scoped bridge metadata, and verifies those bounds in the add-in's automated test suite

#### Scenario: Single-item interactive actions remain O(1) bridge round-trips
- **WHEN** a user triggers a single-equation action such as Insert or Edit
- **THEN** the macro or add-in performs `O(1)` bridge calls for session creation and lookup without adding unbounded polling loops beyond bounded session long-polling
