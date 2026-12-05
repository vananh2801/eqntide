# wps-mathtype-ole-insertion Specification

## Purpose

Defines reliable selection, replacement, and insertion behavior when the WPS Writer add-in edits, toggles, or imports MathType OLE + EMF (`Equation.DSMT4`) Flat OPC packages.

## Requirements

### Requirement: MathType OLE editing and toggling preserve the full equation field range
MathType OLE editing and toggling in WPS Writer SHALL retain the complete verified InlineShape or EMBED field span and any verified adjacent U+200C reset anchor. Code/Result bounds SHALL support hidden delimiters, and a marker-sized shape SHALL NOT shrink the full-field replacement. Trimming SHALL affect only verified accidental trailing paragraph marks or reset anchors.

#### Scenario: Editing a 26-character MathType OLE object preserves its full span
- **WHEN** the user triggers Edit Equation on an existing MathType OLE `InlineShape` whose `Range` is `[285..311]`
- **THEN** the pinned edit range spans the full `[285..311]` object (plus any trailing `U+200C`) rather than clamping to `[285..286]`, so replacement cleanly removes the entire prior OLE field

#### Scenario: Toggling a multi-character MathType OLE object to LaTeX preserves its full span
- **WHEN** the user toggles a MathType OLE `InlineShape` whose `Range` is `[285..311]` to LaTeX text
- **THEN** the entire `[285..311]` OLE object is replaced by the `$...$` LaTeX text without leaving orphan field characters behind

#### Scenario: Hidden field delimiters do not prevent live equation discovery
- **WHEN** a selected newly imported MathType equation is exposed through `Fields`, its `Code` and `Result` provide valid positions, and WPS omits the field delimiters from `Range.Text` or exposes no `Field.InlineShape` handle
- **THEN** the add-in derives the complete field bounds from `Code` and `Result` and validates the equation XML without requiring literal delimiter characters in `Text`
- **AND** toggling replaces the full field, including its hidden instruction and delimiter span, while preserving adjacent prose

#### Scenario: A marker-sized shape does not truncate a full field replacement
- **WHEN** a live field's verified replacement range spans multiple characters but an associated InlineShape reports a one-character marker range
- **THEN** the replacement retains the full field range rather than shrinking to the marker
- **AND** no hidden field code or delimiter remains after successful conversion to LaTeX

#### Scenario: Field fallback respects selection and story boundaries
- **WHEN** live fields include equations outside the highlighted range, in another story, or only partially contained by the highlight
- **THEN** the field-based range fallback excludes those fields from that highlighted-range action
- **AND** unavailable field wrappers or unsupported field types do not authorize replacing unrelated content

### Requirement: MathType OLE + EMF replacement and insertion succeed across WPS range behaviors
WPS Writer SHALL safely import MathType OLE + EMF Flat OPC into the verified target, preserve required size/baseline formatting, and remove only verified imported trailing breaks within document bounds. If host formatting requires a shape handle, lookup SHALL use bounded document fallback and start-offset tolerance. Already formatted batch packages SHALL NOT require document-wide shape lookup for optional formatting.

#### Scenario: Replacing an existing MathType image in WPS when sub-range shape lookup is empty or offset
- **WHEN** the user edits an existing MathType equation picture in WPS, saves in EqnTide Desktop (`Ctrl+S`), and WPS imports the returned `Equation.DSMT4` Flat OPC XML with `range.InlineShapes` empty or the new shape starting within `+1`..`+5` characters of `insertPos`
- **THEN** the add-in locates the inserted inline shape via `doc.InlineShapes` fallback and offset tolerance, applies size and baseline positioning, places the cursor after the equation, and does not report an insertion failure

#### Scenario: Importing a MathType package at or near the end of a WPS document
- **WHEN** the target range is at the end of the document or `insertedEnd` reaches `doc.Range().End`
- **THEN** trailing paragraph-break trimming guards `insertedEnd <= newEnd` and `insertedEnd > insertPos` without throwing an out-of-bounds range error

#### Scenario: Preformatted batch imports do not wait for the global shape index
- **WHEN** a direct or collapsed batch insertion imports a supported MathType Flat OPC package whose dimensions and baseline have been prepared in XML, and WPS has not exposed the new InlineShape locally
- **THEN** the add-in preserves the prepared dimensions, baseline, equation metadata, and continuation formatting without searching every document shape
- **AND** an equation-specific local VML shape type identifier remains valid without requiring the legacy `#_x0000_t75` identifier
- **AND** surrounding prose and verified paragraph boundaries remain intact

### Requirement: Post-insert shape lookup failure does not mask successful XML insertion, and real errors report diagnostics
If XML package import succeeds (`InsertXML` completes without throwing) and the package content was inserted into the document, inability to locate the resulting `InlineShape` solely for optional sizing/baseline alignment SHALL NOT cause the add-in to report a false fatal insertion error; genuine `InsertXML` or range errors SHALL be logged and surfaced with error details.

#### Scenario: InsertXML succeeds even when WPS does not expose the newly inserted InlineShape handle immediately
- **WHEN** `InsertXML` inserts the MathType Flat OPC package without error but WPS exposes no matching `InlineShape` handle for baseline adjustment
- **THEN** the add-in records the unavailable handle via `wpsLog`, either directly or in aggregate batch diagnostics, and completes without showing a false `"Failed to insert MathType OLE + EMF object."` failure alert

#### Scenario: InsertXML throws an error on WPS
- **WHEN** `InsertXML` itself throws a runtime error while importing a MathType Flat OPC package
- **THEN** the add-in logs the underlying error message via `wpsLog` and alerts the user with the failure reason instead of hiding it

### Requirement: MathType OLE insertion and toggling preserve visibility of existing equations without resetting viewport scroll
When the WPS add-in inserts, edits, or toggles a MathType OLE + EMF (`Equation.DSMT4`) equation via `Range.InsertXML` in WPS Writer (Linux or Windows), existing MathType equations outside the modified range SHALL remain visibly rendered in the document without requiring a save-close-reopen cycle, and any post-insert screen refresh SHALL NOT reset the user's viewport scroll position or zoom level.

#### Scenario: Editing or single-toggling one equation keeps other equations visible
- **WHEN** a WPS Writer document contains multiple MathType OLE equations and the user edits one equation (`EditEquation`) or toggles one LaTeX expression (`ToggleLatex`) into MathType
- **THEN** the modified equation is inserted as a valid MathType OLE + EMF object and all existing MathType equations outside that range remain visible in the viewport without saving and reopening

#### Scenario: Partial batch Toggle TeX keeps outside equations visible and preserves scroll position
- **WHEN** the user selects a partial range of LaTeX formulas in a document that also contains existing MathType equations outside the selection and runs `ToggleLatex`
- **THEN** all selected formulas convert to MathType OLE + EMF, existing MathType equations outside the selection remain visibly rendered, and the viewport remains at its scroll position rather than jumping to page 1
