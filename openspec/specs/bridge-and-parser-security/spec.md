# bridge-and-parser-security Specification

## Purpose

Defines security boundaries, authentication, path containment, and resource limits for the local HTTP bridge, desktop single-instance IPC, Office add-in clients, and document/binary parsers while preserving MathType OLE and OOXML output compatibility.

## Requirements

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
