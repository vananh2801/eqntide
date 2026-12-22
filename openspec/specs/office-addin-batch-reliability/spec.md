# office-addin-batch-reliability Specification

## Purpose

Defines reliable, responsive batch LaTeX toggling, fresh equation discovery, Flat OPC payload compaction, selection and font-size validation, bounded host lookups, and macOS bridge discovery across the Microsoft Word VBA template and WPS Office JavaScript add-ins.

## Requirements

### Requirement: Flat OPC compaction and fast shape classification
The Word VBA template and WPS Office add-in SHALL strip non-equation Flat OPC parts before sending equation XML to `/convert/snippet`, and SHALL skip reading XML for shapes whose host metadata identifies them as non-equation objects.

#### Scenario: Bloated Flat OPC parts are stripped before sending snippet requests
- **WHEN** Word or WPS extracts a large (`>= 16 KB`) Flat OPC package containing `/word/styles.xml`, `/word/numbering.xml`, or theme/property parts for equation conversion
- **THEN** those non-equation parts are stripped while `/word/document.xml`, relationships, OLE embeddings, and equation media remain intact

### Requirement: Bounded-concurrency batch conversion and responsive DOM replacement
The Word VBA template and WPS Office add-in SHALL bound concurrent `/convert/snippet` requests (`<= 8` in WPS), release request XML payloads promptly, apply batch DOM replacements in chunks with UI yields, stay silent when all eligible items convert without errors, and report aggregate batch counts via the unified dialog only when items are skipped or fail while isolating HTTP `422` unsupported formulas.

#### Scenario: Large multi-equation batch in WPS caps HTTP concurrency and yields DOM updates
- **WHEN** a user runs batch `Toggle LaTeX` over a selection or document containing dozens of formulas or equations in WPS
- **THEN** at most `8` `/convert/snippet` requests are in flight concurrently, request XML buffers are released upon dispatch, DOM replacements execute in reverse-offset chunks with event-loop yields (`setTimeout`), and all valid targets are converted without triggering bridge 503 overload

#### Scenario: Batch conversion reports summary counts and isolates unsupported formulas
- **WHEN** a batch conversion encounters formulas rejected by the bridge with HTTP `422` alongside valid formulas
- **THEN** valid formulas still convert, the user receives a unified notice with `Found`, `Converted`, and `Skipped / Errors` counts, and a fatal non-422 failure when zero items convert surfaces an explicit error notice
- **AND** when all eligible formulas convert with zero skipped items and zero errors, no modal popup is shown

#### Scenario: WPS starts replacing before all conversions finish
- **WHEN** a ribbon Toggle TeX batch in WPS contains more than eight formulas and bridge responses arrive in either conversion direction
- **THEN** the add-in keeps at most eight items in flight or awaiting replacement combined, and submits further items as capacity becomes available
- **AND** the add-in begins replacing as soon as the next item in reverse document order is ready, even while later items are still converting
- **AND** replacements run serially, with UI yields between groups, and the add-in releases each item's payload and result as soon as they are no longer needed

#### Scenario: Out-of-order results and unsupported formulas preserve document content
- **WHEN** a later result arrives before an earlier item in replacement order, or one formula fails conversion
- **THEN** the add-in applies each successful result at most once to its verified target in reverse document order, leaves failed conversions untouched, and proceeds with other valid targets
- **AND** the summary counts each eligible target once

### Requirement: Safe full-document selection priority, delimiter bounds, and font-size clamping
When a user selects a range (including `Ctrl+A` across multi-page documents), the Word and WPS add-ins SHALL prioritize delimited LaTeX formulas and existing document equations over bare-text LaTeX interpretation, SHALL reject implausible or cross-paragraph delimiter matches, and SHALL sanitize mixed-formatting `font_pt` values (`wdUndefined` / out-of-range) before calling `/convert/snippet`.

#### Scenario: Full-document selection with prose and equations converts equations instead of collapsing prose
- **WHEN** a user presses `Ctrl+A` on a multi-paragraph document containing Vietnamese or English prose with `=` or `-` characters alongside OMML/MathType equations and invokes `Toggle LaTeX`
- **THEN** the add-in converts the equations in the selection rather than treating the entire document text as a single bare LaTeX formula

#### Scenario: Mixed-formatting selection clamps wdUndefined font size
- **WHEN** a selected range in WPS spans mixed font sizes such that `Font.Size` reports `9999999` (`wdUndefined`) or another non-finite/out-of-range value
- **THEN** the add-in clamps or falls back `font_pt` to a valid value in `1.0..200.0` (defaulting to `12.0`) so `/convert/snippet` does not reject the batch with HTTP `400`

#### Scenario: Stray delimiters across blank lines or oversized spans are ignored
- **WHEN** a document contains an unclosed `$$` or oversized span (`> 2000` characters) crossing blank lines, embedded object markers, or table cell markers
- **THEN** batch LaTeX matching rejects the implausible span instead of swallowing multiple paragraphs

### Requirement: macOS bridge token discovery and cold-start parity in WPS add-in
The WPS JavaScript add-in SHALL discover the per-user bridge authentication token from the macOS Application Support path in addition to Linux and Windows paths, and SHALL support launching the desktop editor via `/usr/bin/open` on macOS.

#### Scenario: WPS add-in on macOS locates the bridge token and launches the desktop URI
- **WHEN** the WPS add-in runs on macOS and reads the bridge token or cold-starts `eqntide://`
- **THEN** it checks `~/Library/Application Support/com.eqntide.EqnTide/bridge.token` and falls back to `/usr/bin/open` when `ShellExecute` targets a custom URI

### Requirement: WPS batch MathType insertion performance
WPS Writer for Linux SHALL reduce the median insertion time for the reference LaTeX-to-MathType batch by at least 50% against its recorded baseline build. Insertion time SHALL be measured from immediately before the first document replacement until the final replacement and formatting finish. Equation discovery, shape lookup, bridge conversion, and document replacement timings SHALL be distinguishable so host lookup stalls are not attributed to conversion alone.

#### Scenario: Compare insertion times on the reference document
- **GIVEN** the reference selection contains 4,336 LaTeX formulas and the recorded baseline build converts 4,334 and skips 2
- **WHEN** each build runs at least three times on the same machine and WPS version, starting from an unmodified copy of the same document each time
- **THEN** the optimized build's median insertion time is at most half the baseline median, and the optimized build converts the same 4,334 formulas and skips the same 2
- **AND** bridge conversion and document insertion timings are reported separately

#### Scenario: Discovery stalls and insertion lookup stalls can be distinguished
- **WHEN** a WPS Writer Toggle LaTeX action spends time discovering selected equations before batch conversion or locating imported shapes during insertion
- **THEN** diagnostics report equation discovery separately from the batch's conversion and replacement measurements
- **AND** LaTeX-to-MathType batch diagnostics include shape lookup time so a stale host index is not mistaken for slow bridge conversion

### Requirement: WPS Writer Toggle LaTeX discovers selected equations before document save
WPS Writer SHALL discover supported equations inside a highlighted range without saving or reopening the document. Discovery SHALL support live MathType EMBED fields with stale InlineShapes indexes and independent local/document OMML fallbacks. It SHALL validate equation content, respect selection and story bounds, and deduplicate field and shape representations.

#### Scenario: A sentence with two newly inserted equations toggles in an unsaved document
- **WHEN** the user inserts two MathType equations through EqnTide into an unsaved WPS Writer document, highlights the sentence containing both, and invokes Toggle LaTeX
- **THEN** both equations convert to delimited LaTeX in that action without saving or reopening the DOCX
- **AND** the intervening prose, punctuation, Unicode text, and equations outside the selection remain unchanged
- **AND** the result reports two found, two converted, and zero skipped or failed when both conversions succeed

#### Scenario: Fresh equations toggle again after a LaTeX round trip
- **WHEN** a selected range is converted from equations to LaTeX and then back to MathType, and the user toggles that range to LaTeX again before saving or reopening
- **THEN** discovery finds the newly imported live equations even if WPS has not indexed them as InlineShapes
- **AND** each complete equation field is replaced without leaving hidden instruction or delimiter characters behind

#### Scenario: Native equation collections are exposed only at document scope
- **WHEN** a highlighted range contains native OMML equations but its Range or Selection OMaths getter is missing, empty, or throws while the document collection exposes the equations
- **THEN** discovery examines document candidates within the highlighted range and matching story
- **AND** supported selected equations remain convertible without including equations outside that range

#### Scenario: Live fields and indexed shapes describe the same equation
- **WHEN** WPS exposes one selected MathType equation through both Fields and InlineShapes
- **THEN** discovery submits and counts that equation once while retaining its complete verified field range
- **AND** ordinary fields, images, and drawings do not become equation targets through the field fallback

### Requirement: WPS batch Toggle TeX progress

The WPS add-in SHALL show the processed and total equation counts at the left edge of a temporary pane directly above the Writer status bar during long batch toggles in both directions. The Toggle TeX button label SHALL remain fixed. Batch replacement SHALL retain bounded conversion concurrency and event-loop yields, and SHALL stop progress polling timers and release idle pane resources when the batch finishes or fails.

#### Scenario: Large batch reports progress during insertion
- **WHEN** WPS Writer inserts MathType objects for a selection with hundreds or thousands of formulas
- **THEN** the lower-left progress pane shows the insertion phase and updates the processed count against the total during insertion
- **AND** at most eight snippet conversion requests are in flight and document replacements yield to the WPS event loop between groups
- **AND** the final result reports the counts found, converted, and skipped or failed

#### Scenario: Large batch reports progress in both directions
- **WHEN** a batch converts LaTeX to MathType or MathType to LaTeX
- **THEN** the lower-left progress pane shows progress during bridge conversion and document replacement with counts for the current phase
- **AND** the Toggle TeX button label stays fixed throughout the operation

#### Scenario: Status clears after completion or failure
- **WHEN** a batch finishes or exits early because of an error
- **THEN** the add-in clears its progress message, stops the progress pane polling interval, and closes or releases the temporary progress pane rather than polling indefinitely in the background

### Requirement: WPS batch MathType replacement fidelity
WPS batch LaTeX-to-MathType toggling SHALL preserve text, formatting, and document structure outside the verified formula ranges. Each converted formula SHALL remain an editable MathType OLE object with an EMF preview, size, and baseline appropriate to the original text.

#### Scenario: Replace formulas near paragraph, table, and object boundaries
- **WHEN** a selection contains adjacent formulas, mixed font sizes, or formulas next to a paragraph end, table cell boundary, bookmark, or existing OLE object
- **THEN** each successful replacement affects only its verified formula range
- **AND** surrounding content, formatting, paragraph breaks, cell boundaries, bookmarks, and existing objects are preserved

#### Scenario: Skip a formula without losing its source
- **WHEN** a formula is unsupported or an insertion fails
- **THEN** its original LaTeX remains in the document and the formula is counted as skipped or failed
- **AND** other verified formulas remain eligible for conversion

### Requirement: WPS batch counts reflect confirmed equation targets
WPS batch equation-to-LaTeX toggling SHALL exclude ordinary images and drawings from conversion requests and summary counts. A confirmed equation that fails conversion SHALL count as skipped or failed.

#### Scenario: Convert a document containing MathType and ordinary illustrations
- **WHEN** the user selects the reference DOCX containing 4,338 MathType OLE objects and ordinary illustrations and toggles to LaTeX
- **THEN** WPS reports 4,338 found, 4,338 converted, and zero skipped or failed
- **AND** ordinary illustrations remain in the document

#### Scenario: Ambiguous shape contains supported equation data
- **WHEN** a shape resembles a picture in WPS metadata but its associated content contains a supported equation payload
- **THEN** the add-in includes it in the equation batch

#### Scenario: A confirmed equation cannot be converted
- **WHEN** conversion fails for a confirmed equation
- **THEN** the equation remains in the document and is reported as skipped or failed

### Requirement: WPS Toggle LaTeX requires an equation selection

WPS Toggle LaTeX SHALL convert an equation to LaTeX only when WPS exposes the equation as selected or the highlighted range contains it. A caret immediately before or after an object SHALL leave the object unselected. Toggle LaTeX SHALL continue to support converting delimited LaTeX at the caret into an equation.

#### Scenario: The caret is next to an equation or illustration
- **WHEN** the user places the caret immediately before or after an equation or illustration without selecting the object and invokes Toggle LaTeX
- **THEN** the add-in sends no equation-to-LaTeX conversion request for the adjacent object
- **AND** the adjacent object remains in the document

#### Scenario: The user selects an equation
- **WHEN** the user clicks an equation that WPS exposes as selected or highlights a range containing the equation and invokes Toggle LaTeX
- **THEN** the add-in attempts to convert the selected equation to LaTeX

#### Scenario: The caret is inside delimited LaTeX
- **WHEN** the caret is inside a supported delimited LaTeX expression and the user invokes Toggle LaTeX
- **THEN** the add-in attempts to convert that expression into an equation

### Requirement: Word Toggle LaTeX preserves escaped dollars

Word Toggle LaTeX SHALL treat a dollar preceded by an odd number of consecutive backslashes as literal content when detecting formula delimiters. An even number of consecutive backslashes SHALL leave the dollar eligible to act as a delimiter.

#### Scenario: Literal dollar before a formula

- **WHEN** the user selects prose containing `Giá \$5, công thức $x+1$` and invokes Toggle LaTeX
- **THEN** Word converts only the actual formula and preserves the preceding prose

#### Scenario: Literal dollar inside a formula

- **WHEN** the user selects or places the caret inside a delimited formula containing `\$` and invokes Toggle LaTeX
- **THEN** Word recognizes the complete formula and passes the escaped dollar through to conversion

#### Scenario: Consecutive formulas and escaped dollars

- **WHEN** a selection contains multiple valid formulas separated by text with escaped dollars
- **THEN** Word converts each valid formula once and preserves the text between them

### Requirement: Office and WPS add-ins delegate LaTeX analysis and chunked batch toggling to the Rust bridge
The Word VBA, PowerPoint VBA, WPS Writer JS, and WPS Slides JS add-ins SHALL delegate LaTeX delimiter scanning and bare-formula detection to `POST /analyze/latex`, SHALL dispatch multi-equation Toggle LaTeX conversions through size-bounded chunks to `POST /convert/snippets` carrying a shared `action_id` and `source_app`, and SHALL keep host code focused on selection inspection, range replacement, Undo records, font continuation, and shape placement.

#### Scenario: Multi-formula Toggle LaTeX in Word or WPS uses chunked batch conversion with one action ID
- **WHEN** a user selects a range containing many delimited LaTeX formulas or equations in Word, PowerPoint, WPS Writer, or WPS Slides and invokes Toggle LaTeX
- **THEN** the add-in obtains formula spans via `POST /analyze/latex` (when scanning text), sends conversion payloads in size-bounded chunks to `POST /convert/snippets` with a single `action_id` for the click, and applies returned results in reverse document order while preserving UI responsiveness

#### Scenario: Host-side add-in errors are forwarded to the centralized bridge diagnostic endpoint
- **WHEN** an Office or WPS add-in encounters a host COM/DOM insertion or macro/script error during Toggle LaTeX, Insert, or Edit while the bridge is reachable
- **THEN** the add-in posts a structured error event to `POST /diagnostics/client-error` carrying the active `action_id` or `session_id`, `source_app`, and `operation` before presenting the user alert

### Requirement: Mixed OMML and MathType Toggle LaTeX in Word and WPS Writer
When a user highlights a range containing OMML equations, MathType equations, or both in Microsoft Word or WPS Writer and invokes Toggle LaTeX, the add-in SHALL convert every valid equation of both types to delimited LaTeX in a single action without leaving behind unwrapped OMML text, duplicated original equations, or invalidating remaining equations in the selection.

#### Scenario: Mixed MathType and OMML in the same WPS Writer paragraph convert cleanly
- **WHEN** a user selects a WPS Writer paragraph containing a MathType OLE equation followed by a native OMML equation (or interleaved MathType and OMML equations) and invokes Toggle LaTeX
- **THEN** the add-in converts all MathType equations and all OMML equations to delimited LaTeX without raising a document-changed or signature-mismatch error
- **AND** surrounding prose and punctuation remain intact with accurate aggregate Found, Converted, and Skipped/Errors counts

#### Scenario: Mixed MathType and OMML in Microsoft Word replace OMML without leftover text
- **WHEN** a user selects a Microsoft Word range containing both MathType inline shapes and native OMML equations (including equations at the start or end boundaries of the selection) and invokes Toggle LaTeX
- **THEN** every MathType inline shape and every OMML equation is replaced cleanly by its delimited LaTeX text
- **AND** no unwrapped plain-text remainder of any OMML equation remains in the document after replacement

#### Scenario: Single-type selection continues to convert reliably
- **WHEN** a user selects a range containing only OMML equations or only MathType equations in Word or WPS Writer and invokes Toggle LaTeX
- **THEN** all valid equations in the selection convert to delimited LaTeX cleanly with no leftover equation text or errors

#### Scenario: Dual or overlapping equation representations convert once
- **WHEN** a single selected equation is exposed through overlapping host ranges, both `InlineShapes` and `Fields`, or a dual MathType/OMML container
- **THEN** the add-in deduplicates the representations using full source bounds before queueing batches
- **AND** the equation converts into exactly one delimited LaTeX formula instead of two

### Requirement: Table-cell and boundary OMML Toggle LaTeX replacement avoids duplicating the source line
WPS Writer OMML paragraph replacement SHALL exclude structural end-of-cell markers and final document paragraph breaks before calling `InsertXML`, and SHALL verify surrounding boundaries, break integrity, and OMML removal before committing.

#### Scenario: Multiple OMML lines inside a WPS Writer table cell toggle cleanly including the final cell line
- **WHEN** a user selects two or more OMML equation lines inside a WPS Writer table cell (whether `\r\u0007` is exposed as separate units or a single atomic range unit) and invokes Toggle LaTeX
- **THEN** every line, including the final line before `\r\u0007`, is replaced in place with its delimited LaTeX text while boundary suffixes up to `Math.min(curEnd, newTargetEnd + 32)` remain intact
- **AND** the final original OMML line is not left behind underneath a newly inserted LaTeX line

#### Scenario: Mixed MathType/OMML Phase 2 re-scan and paragraph XML indexing preserve exact equation boundaries
- **WHEN** WPS Writer transitions from Phase 1 MathType replacement to Phase 2 OMML replacement or rewrites paragraph XML containing nested `<m:oMath>` or `<mc:AlternateContent>` nodes
- **THEN** Phase 1 replacements use the full `sourceEnd` bound and keep Phase 2 selection bounds aligned without dropping trailing OMMLs or crossing outside the original selection
- **AND** paragraph XML replacement indexes only active top-level `<m:oMath>` nodes corresponding to host `OMaths`

### Requirement: Batch Toggle LaTeX releases chunk payloads, results, and COM wrappers incrementally
Word VBA, PowerPoint VBA, WPS Writer, and WPS Slides batch Toggle LaTeX pipelines SHALL release converted result payloads, request buffers, per-item source snapshots, and live host COM/DOM target references immediately after each item or chunk is applied rather than retaining all processed targets until the entire batch exits.

#### Scenario: Multi-chunk LaTeX-to-equation and equation-to-LaTeX batches drop completed entries per chunk
- **WHEN** a user runs Toggle LaTeX over a selection spanning multiple chunks in Word, PowerPoint, WPS Writer, or WPS Slides
- **THEN** each chunk's returned Flat OPC XML, converted text, source snapshot, and host COM/Range/Shape wrappers are released as soon as that chunk finishes applying
- **AND** unused tail slots in reusable VBA chunk arrays are cleared when resetting the chunk counter

#### Scenario: Failed slide recovery does not retain per-character font arrays
- **WHEN** WPS Presentation retains a detached recovery record after an unrecoverable replacement failure
- **THEN** the retained record omits per-character formatting arrays and holds only compact scalar shape/text metadata

### Requirement: WPS Writer reloads rotated bridge tokens on HTTP 401/403 without restart
When the per-user `bridge.token` is rotated and the local bridge restarts while WPS Writer is open on Windows or Linux, the WPS Writer add-in SHALL reload the updated token on HTTP `401`/`403` and retry the bridge request automatically so conversion succeeds without restarting WPS Writer.

#### Scenario: Rotate bridge.token while WPS Writer is open on Windows
- **WHEN** `bridge.token` is replaced with a new valid token and `eqntide-cli.exe` restarts while WPS Writer on Windows already has the previous token cached in memory
- **THEN** invoking Toggle LaTeX retries with the newly reloaded token after HTTP `401`
- **AND** converts the selected formula without restarting WPS Writer
