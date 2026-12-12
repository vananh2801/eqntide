# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Batch Toggle LaTeX releases chunk payloads, results, and COM wrappers incrementally
Word VBA, PowerPoint VBA, WPS Writer, and WPS Slides batch Toggle LaTeX pipelines SHALL release converted result payloads, request buffers, per-item source snapshots, and live host COM/DOM target references immediately after each item or chunk is applied rather than retaining all processed targets until the entire batch exits.

#### Scenario: Multi-chunk LaTeX-to-equation and equation-to-LaTeX batches drop completed entries per chunk
- **WHEN** a user runs Toggle LaTeX over a selection spanning multiple chunks in Word, PowerPoint, WPS Writer, or WPS Slides
- **THEN** each chunk's returned Flat OPC XML, converted text, source snapshot, and host COM/Range/Shape wrappers are released as soon as that chunk finishes applying
- **AND** unused tail slots in reusable VBA chunk arrays are cleared when resetting the chunk counter

#### Scenario: Failed slide recovery does not retain per-character font arrays
- **WHEN** WPS Presentation retains a detached recovery record after an unrecoverable replacement failure
- **THEN** the retained record omits per-character formatting arrays and holds only compact scalar shape/text metadata
