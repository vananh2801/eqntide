# office-addin-platform Specification

## Purpose

Defines shared Office and WPS add-in platform behavior: batch reliability, mutation safety, dialogs, localization, and icons.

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

### Requirement: Mutations retain the originating document and story
Word and WPS Writer SHALL preserve the originating document and specific story instance from discovery through mutation, formatting, verification and recovery. Equal numeric offsets or equal story types SHALL NOT authorize access to a different story instance. An unresolvable target SHALL remain unchanged.

#### Scenario: Header and body share the same offsets
- **WHEN** an equation in a header is edited or toggled and body text occupies the same numeric offsets
- **THEN** only the verified header target is eligible for replacement
- **AND** the body remains unchanged even if the host cannot resolve the header target

#### Scenario: Distinct sections expose headers of the same story type
- **WHEN** two section headers or two text frames contain targets with matching offsets and story types
- **THEN** conversion and recovery use the original story instance and do not substitute the other instance

#### Scenario: Story wrappers are missing or stale
- **WHEN** a host cannot retain or re-establish the originating story safely
- **THEN** the affected target is skipped with an actionable explanation before any mutation
- **AND** the add-in does not fall back to the main document story

### Requirement: Replacements preserve recoverable source content
Each replacement SHALL preserve the original text, equation content and supported formatting until its result is verified. A failed replacement SHALL remove artifacts it created and restore its own source changes. Recovery SHALL affect only the transaction's verified target and SHALL NOT undo unrelated user edits or earlier successful batch items.

#### Scenario: Import fails after source deletion
- **WHEN** source deletion succeeds but equation import or LaTeX insertion fails
- **THEN** the original source and supported formatting are restored in the original story or slide
- **AND** the target is counted as failed rather than converted

#### Scenario: Picture preparation or source removal fails
- **WHEN** a replacement picture cannot be prepared, or removing its source fails
- **THEN** the original source remains or is restored and the transaction removes its new picture
- **AND** no duplicate equation is reported as a successful replacement

#### Scenario: A mutation changes content and then throws
- **WHEN** a host mutation reports an error after partially changing the target
- **THEN** recovery examines the actual target state and restores only the verified transaction changes
- **AND** the add-in does not assume that an exception means no mutation occurred

### Requirement: Uncertain recovery stops further mutation
If the host prevents verified recovery, the add-in SHALL stop further mutations in that action, identify the affected target and report the recovery failure. It SHALL retain available recovery information and SHALL NOT count the failed target as converted or retry a destructive step against an uncertain target.

#### Scenario: Recovery import also fails
- **WHEN** both the replacement and restoration of the captured source fail
- **THEN** the action stops before modifying another target
- **AND** the user is told which target requires inspection and which earlier targets completed

### Requirement: Source content is revalidated before replacement
Before mutation, all four add-ins SHALL verify the originating document or presentation, story or slide, target identity and expected source content. A source changed by the user, deleted or ambiguously relocated SHALL remain untouched by the pending result. Equivalent host serialization changes SHALL NOT alone invalidate unchanged equation content.

#### Scenario: Text changes without changing length
- **WHEN** a pending conversion of `$x$ tail` finds `abc tail` at the original target
- **THEN** the add-in preserves `abc tail`, inserts no equation for that target and reports a source conflict

#### Scenario: Identical formulas exist elsewhere
- **WHEN** the original formula has moved or disappeared and another identical formula exists elsewhere
- **THEN** the add-in does not substitute the other formula using a text-only search

#### Scenario: Host rewrites relationship identifiers
- **WHEN** neighboring successful replacements change serialized relationship or part identifiers but the target equation content and owner remain equivalent
- **THEN** the unchanged target remains eligible for conversion

### Requirement: Session results belong to the current action
Each host SHALL apply session results only to their originating current action and captured target. Superseded, cancelled, closed or already applied actions SHALL reject late callbacks. Opening a later WPS editing session SHALL invalidate earlier pending session opens before their responses arrive.

#### Scenario: Session opens finish out of order
- **WHEN** session A is requested before B but A's open response arrives after B's
- **THEN** B remains the current session and A cannot replace or cancel B's wait
- **AND** the abandoned session is cancelled when its identifier becomes available

#### Scenario: A duplicate ready callback arrives
- **WHEN** a ready result is delivered more than once for the same action
- **THEN** at most one replacement is committed and later deliveries do not mutate the target

#### Scenario: Document or presentation changes during editing
- **WHEN** the originating owner closes or another document or presentation becomes active before a result is applied
- **THEN** the pending result does not modify the newly active owner
- **AND** returning later does not automatically revive an invalidated action

#### Scenario: Equivalent WPS document wrappers are returned
- **WHEN** WPS returns fresh wrappers for the same still-open document and the captured owner and target remain verifiable
- **THEN** the valid action remains usable without relying solely on JavaScript wrapper equality

### Requirement: Long-poll timeout does not finish a valid session
WPS Writer and WPS Presentation SHALL continue waiting after a normal bridge wait timeout while the originating session remains current. At most one wait request SHALL be active per session. Transport retries SHALL be bounded, and terminal failures SHALL clear local session state and surface an error without modifying the source.

#### Scenario: The user saves after more than five minutes
- **WHEN** one or more wait requests time out before the user saves a still-valid editing session
- **THEN** a subsequent wait receives the ready result and the equation is applied once

#### Scenario: Cancellation occurs during a timeout or retry
- **WHEN** the action is cancelled or superseded while another wait is being scheduled
- **THEN** no additional wait is started for that action and no late result changes the document

#### Scenario: Transport failures exhaust the retry allowance
- **WHEN** consecutive connection failures exhaust the configured retry allowance
- **THEN** the add-in ends the local wait with an explicit error and preserves the source

### Requirement: Mutation and event re-entry are serialized
Each host SHALL prevent overlapping mutation phases from interleaving against the same action context. VBA re-entry during an active macro SHALL leave its active context intact. WPS event handlers triggered by owned mutations SHALL NOT start recursive cleanup or invalidate the same transaction as an external edit.

#### Scenario: A VBA command is invoked during DoEvents
- **WHEN** another EqnTide mutation command is invoked while a Word or PowerPoint macro is active
- **THEN** the second invocation does not start a nested mutation or overwrite the first macro's target and request state

#### Scenario: WPS emits a change event during rollback
- **WHEN** an owned replacement or recovery emits host change events
- **THEN** the add-in completes that transaction without recursively correcting unrelated content

### Requirement: Batch results distinguish conversion from committed replacement
Batch summaries SHALL count each eligible target once and report conversion success only after its host replacement commits. Recoverable failures SHALL leave other verified targets eligible. Source conflicts or uncertain recovery SHALL stop the affected action with accurate converted and remaining counts.

#### Scenario: One host insertion fails in a mixed batch
- **WHEN** several formulas convert successfully but one host insertion fails and is restored
- **THEN** the restored target counts as failed and other verified targets can complete
- **AND** supported formulas, ordinary images and native OMML restrictions retain their existing behavior

#### Scenario: A later target becomes unsafe
- **WHEN** a source conflict is detected after earlier batch items committed
- **THEN** earlier completed items remain committed, later items are not mutated and the summary identifies the partial completion

### Requirement: Failed presentation edits retain original shape properties
If editing or toggling a presentation equation fails, the original shape SHALL retain its content, placement, dimensions, rotation, stacking order and any existing hyperlink, animation or group membership. A target whose recovery cannot be guaranteed SHALL be declined before destructive replacement.

#### Scenario: A transformed linked or animated equation cannot be replaced
- **WHEN** picture insertion or source deletion fails while editing a scaled, rotated, linked, animated or grouped equation
- **THEN** the original shape and its attached behavior remain unchanged and no replacement artifact is left behind

### Requirement: Word declines unsupported Flat OPC stories before deletion and falls back to text recovery
Before importing a Flat OPC MathType package via `InsertXML`, Microsoft Word SHALL decline stories where Word rejects Flat OPC insertion (including footnotes, endnotes, and text frames) before mutating or deleting source text. If an unexpected `InsertXML` failure occurs after text deletion and Flat OPC restoration also fails, recovery SHALL fall back to restoring the captured source text so the user's formula is not lost.

#### Scenario: Toggle LaTeX in a Word footnote, endnote, or textbox preserves source text
- **WHEN** a user invokes Toggle LaTeX on delimited LaTeX inside a Word footnote, endnote, or textbox shape
- **THEN** the add-in declines the unsupported story before deleting source text
- **AND** the original delimited LaTeX and any sibling textboxes or body sentinels remain intact

#### Scenario: InsertXML recovery falls back when Flat OPC restore is rejected
- **WHEN** Word deletes source text during an `InsertXML` failure and restoring the Flat OPC snapshot also throws
- **THEN** recovery restores the captured source text into the originating story range and reports the target as failed rather than leaving the source deleted

### Requirement: Word native OMML editing removes the OMath container cleanly before replacement
When replacing a native Word `OMath` equation during Edit Equation, Microsoft Word SHALL remove or unwrap the `OMath` container cleanly before inserting the replacement Flat OPC package so the edit does not fail with `Cannot edit Range`.

#### Scenario: Edit an inline native OMML equation and save as OMML
- **WHEN** a user selects an inline native Word OMML equation, invokes Edit Equation, modifies the formula, and saves back in OMML mode
- **THEN** the existing `OMath` is replaced cleanly with the updated OMML equation
- **AND** no `Cannot edit Range` recovery error or recovery export file is triggered

### Requirement: WPS Presentation declines linked pictures and multiline bulleted textboxes before mutation
Before modifying or converting targets in WPS Presentation (Windows and Linux), the add-in SHALL detect linked pictures whenever the host exposes link identity via shape type or link metadata (`LinkFormat`) before reading equation tags, and SHALL decline any LaTeX conversion inside a multiline bulleted textbox even when individual LaTeX spans do not themselves contain line breaks.

#### Scenario: Tagged linked picture is declined before conversion
- **WHEN** a user selects a linked picture (including a picture exposed with `Type = 13` and a non-empty `LinkFormat.SourceFullName`) carrying EqnTide tags and invokes Toggle LaTeX or Edit Equation in WPS Presentation
- **THEN** the add-in declines the target with the grouped/linked safety notice
- **AND** the linked picture remains intact on the slide

#### Scenario: Single-line LaTeX inside a multiline bulleted textbox is declined
- **WHEN** a user selects a multiline bulleted textbox containing single-line delimited LaTeX spans (such as `Item 1 $u_1$\rItem 2 $u_2$`) and invokes Toggle LaTeX in WPS Presentation
- **THEN** the add-in declines destructive replacement before removing text or adding equation pictures
- **AND** the original multiline bulleted textbox remains unchanged

### Requirement: WPS Writer clamps story-local prefix bounds to non-zero story start offsets
When WPS Writer exposes non-main stories (such as headers and footers) using global non-zero starting offsets, source capture, validation, mutation snapshots, and rollback SHALL clamp prefix bounds to the originating story's actual start offset (`getDocStart(doc)`) rather than assuming offset `0`, so header and footer conversions succeed in both directions without stepping back into the main document body.

#### Scenario: Toggle LaTeX in a WPS Writer header or footer with non-zero global offsets
- **WHEN** a user enters a WPS Writer header or footer whose story range starts at a non-zero global offset (such as `119..139`) and invokes Toggle LaTeX in either direction
- **THEN** prefix capture stays within the originating header or footer story and conversion succeeds in both directions
- **AND** other section headers and the main body remain untouched

### Requirement: Authenticated local bridge dialog notification endpoint
The local bridge server SHALL expose an authenticated `POST /dialog/notify` endpoint requiring the per-user `X-EqnTide-Token` header and loopback host/origin validation. It SHALL validate and bound structured notice payloads (`code`, `level`, `source_app`, optional `stats`, optional `detail`, and fallback text), return HTTP `202 Accepted` immediately without blocking the caller, and replace any previously active notice dialog before displaying the new notice.

#### Scenario: Authenticated add-in posts a structured notice
- **WHEN** an Office or WPS add-in sends a valid `POST /dialog/notify` request with `X-EqnTide-Token`
- **THEN** the bridge accepts the payload, replaces any previously open notice popup, dispatches the dialog request asynchronously, and responds immediately with HTTP `202`

#### Scenario: Unauthenticated or malformed notice requests are rejected
- **WHEN** a client sends `POST /dialog/notify` without a valid `X-EqnTide-Token` or with malformed JSON
- **THEN** the bridge rejects the request with HTTP `401`/`403` or `400` without launching a dialog

### Requirement: Lightweight standalone EqnTide popup dialog with three-language localization
`eqntide-desktop --dialog` SHALL read a JSON notice payload from standard input, load persisted desktop settings, and render a compact always-on-top EqnTide popup without activating the main editor window. It SHALL localize canonical notice codes into English (`en`), Vietnamese (`vi`), or Russian (`ru`), show conversion counts and copyable error details when present, and dismiss on **OK**, `Enter`, or `Escape`.

#### Scenario: Popup displays localized notice in active desktop language
- **WHEN** `eqntide-desktop --dialog` receives a notice with a known `code` while the persisted desktop language is Vietnamese or Russian
- **THEN** the popup renders the title, body, count labels, and buttons in the configured language using EqnTide's active Ayu Light or Dark theme

#### Scenario: Popup renders copyable error details and stays open until dismissed
- **WHEN** a notice includes non-empty `detail` text
- **THEN** the popup shows the detail in a scrollable block alongside a **Copy details** button and an **OK** button, and remains open after copying until the user clicks **OK** or presses `Enter` or `Escape`

#### Scenario: Unknown notice code falls back safely to supplied English text
- **WHEN** `eqntide-desktop --dialog` receives an unrecognized `code`
- **THEN** it renders the payload's sanitized fallback title and message rather than failing or exposing raw internal keys

### Requirement: Popup theme, borderless card layout, and cross-platform presentation
`eqntide-desktop --dialog` SHALL use the desktop Ayu Light/Dark theme (applying adaptive image accent only when an existing background image is active), render borderless stats and detail cards on a seamless `app_bg` canvas with content-fitted height, style right-aligned footer buttons with shared borderless focus-follows-accent states and geometry, set Wayland `app_id = "eqntide"` on Linux, and render its initial hidden frame before centering on Windows.

#### Scenario: Adaptive accent applies only when image background mode is active
- **WHEN** persisted settings use `Solid` background mode with a stale cached `background_accent`, or disable adaptive accent
- **THEN** the popup renders with the pure Ayu Light or Dark accent color
- **AND** when persisted settings use `Image` background mode with adaptive accent enabled and an existing background image file, the popup applies that image accent color

#### Scenario: Dialog height fits content cleanly without footer contrast strip or detail clipping
- **WHEN** the popup renders a short informational notice or an error notice with stats and detail lines
- **THEN** the footer shares the same `app_bg` canvas as the body, the stats and detail blocks render as borderless cards, and the window height resizes to fit all content without clipping the detail block

#### Scenario: Notice footer buttons use borderless focus-follows-accent styling and shared dialog button geometry
- **WHEN** `eqntide-desktop --dialog` displays **OK** alone or **Copy details** alongside **OK**
- **THEN** both buttons render borderless (`Stroke::NONE`) at `30px` height, `>= 80px` minimum width, `16px × 6px` internal padding, and `12px` horizontal spacing in a right-aligned footer; **OK** initially holds keyboard focus with `selected_bg`/`selected_fg` (`selected_hover_bg` when hovered or pressed), moving keyboard focus to **Copy details** moves the `selected_bg`/`selected_fg` tint to **Copy details** (including its icon) while **OK** returns to neutral `control_bg`/`text_primary`, and hovering an unfocused button uses neutral `control_hover_bg`/`text_primary`

#### Scenario: Cross-platform window presentation works on Linux Wayland and Windows
- **WHEN** `eqntide-desktop --dialog` launches on Linux Wayland or Windows
- **THEN** Linux sets `app_id = "eqntide"` with the bundled window icon and desktop decorations, and Windows renders the initial hidden frame directly in `about_to_wait`, centers the popup on the active monitor, and displays it without stalling on `WM_PAINT`

### Requirement: Unified notification trigger rules and ribbon-language fallback across all add-ins
Word, PowerPoint, WPS Writer, and WPS Presentation add-ins SHALL route user-facing notifications through a unified helper posting to `POST /dialog/notify` with a short timeout and fallback to a Unicode-safe host alert (`MessageBoxW` in VBA, `alert()` in WPS) localized into the active startup host session language (`en`, `vi`, or `ru`) when unreachable. All four add-ins SHALL stay silent when `Toggle LaTeX` converts 100% of found items.

#### Scenario: 100% successful Toggle LaTeX completes silently across all four add-ins
- **WHEN** `Toggle LaTeX` converts all found formulas or equations with zero skipped items and zero errors in Word, PowerPoint, WPS Writer, or WPS Presentation
- **THEN** the add-in completes without calling `/dialog/notify`, `MessageBoxW`, `MsgBox`, or `alert()`

#### Scenario: Partial or failed Toggle LaTeX opens the unified notice with counts and detail
- **WHEN** `Toggle LaTeX` skips unsupported items or encounters conversion or recovery errors in any add-in
- **THEN** the add-in posts a structured notice containing `found`, `converted`, and `skipped` counts plus error details to `/dialog/notify`, or displays the localized summary in the active desktop language via `MessageBoxW`/`alert()` if the bridge is unreachable

#### Scenario: Single-formula Toggle LaTeX failure reports full counts in both cursor and selection modes
- **WHEN** `Toggle LaTeX` fails to convert a single formula (whether the cursor is collapsed inside the formula or the formula is highlighted) in Word, PowerPoint, WPS Writer, or WPS Presentation
- **THEN** the add-in posts `code: "toggle_failed"` with `level: "error"`, `stats: { found: 1, converted: 0, skipped: 1 }`, and error detail to `/dialog/notify` (or includes the localized `Found` / `Converted` / `Skipped / Errors` counts in the offline fallback alert)

#### Scenario: Offline bridge falls back immediately to standardized English host alert
- **WHEN** an add-in triggers a pre-bridge validation notice or connection error while the local bridge is offline and the saved desktop language is English (or not yet set)
- **THEN** it falls back to `MessageBoxW`/`MsgBox` or `alert()` using standardized English wording without cold-starting EqnTide desktop just to display an error

#### Scenario: Offline bridge falls back immediately to a localized Unicode host alert
- **WHEN** an add-in triggers a pre-bridge validation notice or connection error while the local bridge is offline and the saved desktop language is Vietnamese or Russian
- **THEN** Word and PowerPoint VBA render the localized message and count labels through Win32 `MessageBoxW` without Windows ANSI codepage corruption (`???`), and WPS Writer and WPS Presentation render the localized UTF-8 text through `alert()` without cold-starting EqnTide desktop just to display an error

### Requirement: Single-source add-in localization catalog and drift verification
All Ribbon group labels, button labels, screentips, supertips, status/progress text, and offline fallback alert strings for Word, PowerPoint, WPS Writer, and WPS Presentation SHALL originate from `locales/{en,vi,ru}/` (`addin.json` and `desktop.json` `addin_dialog.*`) and compile deterministically into the four add-ins with automated drift verification.

#### Scenario: Editing a locale catalog and running synchronization updates all four add-ins
- **WHEN** a developer updates a localized string in `locales/{en,vi,ru}/addin.json` or `locales/{en,vi,ru}/desktop.json` (`addin_dialog.*`) and runs the add-in locale sync script
- **THEN** the generated pure-ASCII VBA lookup tables in `addins/word/EqnTide.bas` and `addins/powerpoint/EqnTide.bas` and the UTF-8 catalogs in `addins/wps-docs/scripts/i18n.js` and `addins/wps-slides/scripts/i18n.js` update deterministically

#### Scenario: Stale generated add-in locale tables fail automated verification
- **WHEN** a locale JSON entry diverges from the generated VBA or WPS add-in localization tables
- **THEN** the verification check fails and identifies the out-of-sync add-in target

#### Scenario: VBA modules remain strictly ASCII-only after localization generation
- **WHEN** Vietnamese and Russian translations are generated into `addins/word/EqnTide.bas` and `addins/powerpoint/EqnTide.bas`
- **THEN** every non-ASCII code point is encoded via ASCII VBA `ChrW$` expressions so `build_dotm.py` and `build_ppam.py` ASCII validation succeeds without mojibake

### Requirement: Offline desktop language synchronization for all add-ins
EqnTide desktop startup and settings persistence SHALL atomically write the active language code (`en`, `vi`, or `ru`) to `<data_local_dir>/ui.language` without modifying installed WPS `jsaddons` directories so all four add-ins read the saved desktop language offline without invalidating WPS add-in integrity hashes, defaulting to `en` when absent or invalid.

#### Scenario: Desktop language change persists offline indicator without mutating WPS add-in directories
- **WHEN** the user selects `Tiếng Việt` (`vi`) or `Русский` (`ru`) in EqnTide desktop Settings
- **THEN** `<data_local_dir>/ui.language` is updated atomically with the new language code alongside settings persistence
- **AND** installed WPS `jsaddons` directories are left untouched so WPS Office does not re-prompt to confirm a new or modified add-in on restart

#### Scenario: Fresh install without language indicator defaults cleanly to English
- **WHEN** an Office or WPS add-in loads before `ui.language` exists or encounters an unrecognized language code
- **THEN** the add-in resolves its active language to `en` without error

### Requirement: Dynamic Ribbon labels and tooltips loaded on host startup across all four add-ins
Word (`customUI14.xml`), PowerPoint (`customUI14.xml`), WPS Writer (`ribbon.xml`), and WPS Presentation (`ribbon.xml`) SHALL preserve the brand tab label `EqnTide` and supply dynamic Ribbon group labels, button labels, screentips, and supertips in `en`, `vi`, or `ru` resolved at add-in startup, keeping the active host session consistent until the host application restarts.

#### Scenario: Ribbon displays localized labels and tooltips matching saved desktop language
- **WHEN** Word, PowerPoint, WPS Writer, or WPS Presentation opens while the saved desktop language is Vietnamese or Russian
- **THEN** the `EqnTide` Ribbon groups (`Công thức` / `Công cụ`, `Формулы` / `Инструменты`) and buttons (`Chèn công thức`, `Sửa công thức`, `Chuyển đổi LaTeX`, `Chuyển đổi hàng loạt`; `Вставить формулу`, `Изменить формулу`, `Преобразовать LaTeX`, `Пакетная обработка`) plus their screentips and supertips display in that language

#### Scenario: Switching language in desktop Settings applies after restarting the host application
- **WHEN** the user switches language in EqnTide desktop Settings while Word, PowerPoint, WPS Writer, or WPS Presentation is already open
- **THEN** the open host session retains its startup Ribbon and offline fallback language without mid-session invalidation, and displays the newly selected language on the next restart of the host application

### Requirement: Localized status and progress indicators in add-ins
Word `StatusBar` progress messages and WPS Writer progress taskpane phase labels SHALL display in the active host session language loaded at add-in startup (`en`, `vi`, or `ru`).

#### Scenario: Batch conversion progress text renders in active desktop language
- **WHEN** a multi-formula Toggle LaTeX operation runs in Word or WPS Writer while the saved desktop language is Vietnamese or Russian
- **THEN** Word's `StatusBar` (`EqnTide: Đang chuyển đổi công thức (x / y)...` / `EqnTide: Преобразование формул (x / y)...`, `EqnTide: Đang quét công thức (x)...` / `EqnTide: Поиск формул (x)...`) and WPS Writer's progress pane (`Đang chuyển sang LaTeX` / `Đang chèn công thức`, `Замена на LaTeX` / `Вставка формул`) display in that language

### Requirement: Host-scoped add-in dialog localization and consistent locale code validation
Add-in localization generation SHALL emit only dialog messages applicable to each host (omitting slide-only messages such as `dialog.no_active_slide` and `dialog.omml_unsupported_in_slides` from Word and WPS Writer, and omitting document-only messages such as `dialog.no_active_document` from PowerPoint and WPS Presentation), and CI SHALL explicitly run add-in locale and shared-source drift checks.

#### Scenario: Writer and Word add-ins exclude slide-only dialog entries
- **WHEN** `sync_addin_locales.py` generates localization tables for `word`, `wps-docs`, `powerpoint`, and `wps-slides`
- **THEN** `word` and `wps-docs` exclude `dialog.no_active_slide` and `dialog.omml_unsupported_in_slides`, while `powerpoint` and `wps-slides` exclude `dialog.no_active_document`

#### Scenario: Shared WPS and VBA add-in sources stay synchronized under CI drift checks
- **WHEN** shared WPS JavaScript modules, shared Ribbon icons, or shared VBA helpers under `addins/shared/` diverge from the checked-in add-in files
- **THEN** the automated drift verification script fails and identifies the out-of-sync add-in target

### Requirement: Distinct per-action Ribbon icons in Microsoft Word template
The generated Microsoft Word global template (`addins/word/EqnTide.dotm`) SHALL embed distinct `32x32` `#1D78B8` PNG icons from `assets/icons/generated/office-ribbon/` (derived from `assets/icons/sources/tabler/`) for each Ribbon command button rather than reading from `addins/wps-docs/` or reusing a single shared logo image.

#### Scenario: Word customUI14 maps each Ribbon button to its assigned image relationship
- **WHEN** `addins/word/build_dotm.py` generates `EqnTide.dotm`
- **THEN** `customUI/customUI14.xml` and `customUI/_rels/customUI14.xml.rels` bind `btnInsertEquation` to `pencil-plus`, `btnEditEquation` to `edit`, `btnToggleLatex` to `tex`, and `btnBatchConverter` to `file-type-docx` as `32x32` PNG images under `customUI/images/`

### Requirement: Distinct per-action Ribbon icons in WPS Writer add-in
The WPS Writer JS add-in (`addins/wps-docs/`) SHALL return distinct `32x32` `#1D78B8` PNG icons per control ID from `GetImage(control)` for all four equation Ribbon buttons (`btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, `btnBatchConverter`) without bundling obsolete upgrade taskpane files.

#### Scenario: WPS Ribbon GetImage resolves distinct PNG assets by control ID
- **WHEN** WPS invokes `GetImage(control)` for `btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, or `btnBatchConverter`
- **THEN** it returns the control's dedicated PNG path (`pencil-plus`, `edit`, `tex`, or `file-type-docx` respectively), falling back to `assets/icon-32.png` only for unrecognized IDs

### Requirement: Third-party Tabler Icons attribution and packaging
The repository SHALL document the Tabler Icons MIT license (`Copyright (c) 2020-2026 Paweł Kuna`, `assets/icons/sources/tabler/LICENSE.txt`) in `NOTICE` and `README.md`, and native distribution packages SHALL retain only runtime brand icons and the Tabler license notice in `icons/` without bundling build-time-only icon sources or desktop/palette pre-rendered assets.

#### Scenario: Attribution files and native packages include Tabler Icons license notice
- **WHEN** `NOTICE`, `README.md`, and native release staging (`scripts/packaging/package_native.py`) are inspected
- **THEN** `NOTICE` and `README.md` identify Tabler Icons, its copyright holder, MIT License, and `assets/icons/sources/tabler/LICENSE.txt`, and staged `icons/` contains `icon.png`, `icon.ico`, and `tabler-LICENSE.txt` while excluding `sources/`, desktop PNGs, and palette sprite atlases

### Requirement: Distinct per-action Ribbon icons in Microsoft PowerPoint add-in
The generated Microsoft PowerPoint add-in (`addins/powerpoint/EqnTide.ppam`) SHALL embed distinct `32x32` `#1D78B8` PNG icons from `assets/icons/generated/office-ribbon/` for each equation Ribbon command button (`btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, `btnBatchConverter`) under `customUI/images/`.

#### Scenario: PowerPoint customUI14 maps each Ribbon button to its assigned image relationship
- **WHEN** `addins/powerpoint/build_ppam.py` generates `EqnTide.ppam`
- **THEN** `customUI/customUI14.xml` and `customUI/_rels/customUI14.xml.rels` bind `btnInsertEquation` to `pencil-plus`, `btnEditEquation` to `edit`, `btnToggleLatex` to `tex`, and `btnBatchConverter` to `file-type-docx` as `32x32` PNG images under `customUI/images/`

### Requirement: Distinct per-action Ribbon icons in WPS Presentation add-in
The WPS Presentation JS add-in (`addins/wps-slides/`) SHALL return distinct `32x32` `#1D78B8` PNG icons per control ID from `GetImage(control)` for all Ribbon buttons and fall back to `assets/icon-32.png` for unrecognized IDs.

#### Scenario: WPS Slides Ribbon GetImage resolves distinct PNG assets by control ID
- **WHEN** WPS Presentation invokes `GetImage(control)` for `btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, or `btnBatchConverter`
- **THEN** it returns the control's dedicated PNG path (`pencil-plus`, `edit`, `tex`, or `file-type-docx` respectively), falling back to `assets/icon-32.png` only for unrecognized IDs
