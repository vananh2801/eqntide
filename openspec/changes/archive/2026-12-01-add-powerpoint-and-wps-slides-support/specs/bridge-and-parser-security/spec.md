# Spec Delta

## MODIFIED Requirements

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

### Requirement: Bridge bounds request sizes, concurrency, wait timeouts, and stale state
The bridge SHALL enforce an upper bound on HTTP request body size, bounded request concurrency, a clamped maximum long-poll timeout, and periodic cleanup of expired sessions and temporary `.emf`, `.png`, and `.pptx` session and snippet preview files.

#### Scenario: Oversized HTTP body is rejected
- **WHEN** a client sends a request body exceeding the configured maximum size limit
- **THEN** the bridge MUST reject the request with HTTP 413 without allocating unbounded memory

#### Scenario: Stale sessions and temporary EMF previews are cleaned up
- **WHEN** sessions expire past the retention window or are cancelled/removed
- **THEN** the session manager MUST evict stale entries and delete associated temporary `.emf` files

#### Scenario: Stale sessions and temporary PNG and PPTX previews are cleaned up
- **WHEN** sessions expire past the retention window or are cancelled/removed after rendering PNG or `.pptx` slide artifacts, or snippet temp files exceed the retention age
- **THEN** the bridge MUST delete associated temporary `.png` and `.pptx` session files and sweep expired `eqntide_snippet_*.{emf,png,pptx}` files

## ADDED Requirements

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
