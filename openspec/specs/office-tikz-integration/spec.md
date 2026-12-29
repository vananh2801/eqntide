# office-tikz-integration Specification

## Purpose

Integrates TikZ insertion, double-click/Edit round-tripping, and standalone Toggle TikZ conversion across the local HTTP bridge and all four supported Office and WPS add-ins (Word, PowerPoint, WPS Writer, and WPS Presentation).

## Requirements

### Requirement: Bridge TikZ session, compilation, extraction, and analysis API
The local authenticated HTTP bridge SHALL extend `/session/open`, `/session/:id/update`, and `/session/:id/wait` to support `kind: "tikz"` sessions without breaking existing equation sessions, and SHALL expose authenticated `POST /tikz/compile`, `POST /tikz/extract`, and `POST /analyze/tikz` endpoints. Published TikZ PNG artifacts SHALL remain in the private preview directory with existing stale-file cleanup rules.

#### Scenario: Opening a TikZ session switches Desktop to the TikZ tab
- **WHEN** an add-in calls `POST /session/open` with `kind: "tikz"` and existing PNG/Flat OPC or shape tag data
- **THEN** the bridge extracts the TikZ metadata, notifies EqnTide Desktop to focus the TikZ tab with that session, and returns the updated PNG path, physical point dimensions, and shape tag upon save

#### Scenario: Direct compile and extract endpoints
- **WHEN** an add-in calls `POST /tikz/compile` with a `\begin{tikzpicture}...\end{tikzpicture}` snippet
- **THEN** the bridge compiles it with the active default template and engine, embeds `EqnTideTikZ` metadata in the PNG, publishes the PNG file, and returns its path, `width_pt`, `height_pt`, and shape tag

### Requirement: Ribbon TikZ controls across Word, PowerPoint, WPS Writer, and WPS Slides
All four add-ins SHALL add a dedicated **TikZ** Ribbon group on `TabEqnTide` with localized **Insert TikZ Image** (`photo-plus`), **Edit TikZ Image** (`photo-edit`), and **Toggle TikZ** (`photo-code`) buttons in that order, keeping **Toggle TikZ** separate from **Toggle LaTeX**. Inserted TikZ images SHALL be PNG pictures sized to their physical `width_pt` and `height_pt` (zero baseline shift) with fallback shape metadata (`AlternativeText` starting with `EqnTideTikZ:` and PowerPoint `Tags`).

#### Scenario: Inserting a TikZ image from the Ribbon
- **WHEN** a user clicks **Insert TikZ Image** in Word, PowerPoint, WPS Writer, or WPS Slides and saves in EqnTide Desktop
- **THEN** the add-in inserts the compiled PNG picture at the cursor or slide with exact physical dimensions and EqnTide TikZ shape metadata

### Requirement: Double-click and Edit round-tripping for TikZ pictures
Word (Windows), PowerPoint (Windows), and WPS Writer (Windows and Linux) SHALL intercept double-clicks on EqnTide TikZ pictures and open EqnTide Desktop on the TikZ tab with the saved source. All four hosts SHALL open the TikZ tab when clicking **Edit TikZ Image** or **Edit Equation** on a single selected TikZ picture. Saving SHALL replace the existing TikZ picture in place without affecting ordinary non-TikZ images.

#### Scenario: Clicking Edit TikZ Image without a single selected TikZ picture
- **WHEN** a user clicks **Edit TikZ Image** without a single TikZ picture selected
- **THEN** the add-in shows a notice asking the user to select a single TikZ image and does not open an editor session

#### Scenario: Double-clicking a TikZ picture in Word, PowerPoint, or WPS Writer
- **WHEN** a user double-clicks an EqnTide TikZ picture
- **THEN** the host cancels default picture activation and opens EqnTide Desktop's TikZ tab pre-loaded with the saved code, template, engine, and DPI

#### Scenario: Double-clicking an ordinary picture remains untouched
- **WHEN** a user double-clicks a normal photograph without EqnTide equation or TikZ metadata
- **THEN** the add-in leaves the host's default behavior untouched

### Requirement: Separate Toggle TikZ conversion between code and pictures
Clicking **Toggle TikZ** on selected TikZ pictures SHALL replace each picture with its clean `\begin{tikzpicture}...\end{tikzpicture}` source code without prepending the preamble template. Clicking **Toggle TikZ** on text containing `\begin{tikzpicture}...\end{tikzpicture}` blocks SHALL compile each block via the bridge and replace it with the tagged PNG picture while isolating per-block failures.

#### Scenario: Toggle TikZ from picture back to tikzpicture code
- **WHEN** a user selects a TikZ picture and clicks **Toggle TikZ**
- **THEN** the add-in replaces the picture with its clean `\begin{tikzpicture}...\end{tikzpicture}` block

#### Scenario: Toggle TikZ from code to picture with partial error isolation
- **WHEN** a user selects text containing one valid and one invalid `\begin{tikzpicture}...\end{tikzpicture}` block and clicks **Toggle TikZ**
- **THEN** the valid block is replaced by a tagged TikZ PNG picture and the invalid block stays untouched with a diagnostic notice

### Requirement: Word preserves TikZ placement across edits and conversions
Word SHALL recognize explicitly selected floating EqnTide TikZ pictures after dragging or changing text wrapping. Editing and toggling SHALL preserve the anchor, relative position, alignment and wrapping of the floating object without replacing text at its anchor. Inline diagrams SHALL retain paragraph alignment.

#### Scenario: Edit after moving a wrapped picture
- **WHEN** a user moves a wrapped TikZ picture and opens it with Edit TikZ Image, Edit Equation or double-click
- **THEN** the editor loads that picture's source and saving updates the picture at its current placement with the compiled dimensions

#### Scenario: Toggle a floating picture twice
- **WHEN** a user toggles a floating TikZ picture to source
- **THEN** Word shows editable source in a floating text box
- **AND** toggling that box back uses its current code and placement and produces an editable TikZ picture

#### Scenario: Protect the original and unrelated content
- **WHEN** a floating selection contains an ordinary picture or a TikZ conversion fails
- **THEN** ordinary pictures, failed items and surrounding document text remain intact

#### Scenario: Inline paragraph alignment
- **WHEN** an inline picture is inserted, edited and toggled in a left, center or right aligned paragraph
- **THEN** Word keeps the paragraph alignment and returns the diagram inline

### Requirement: WPS Writer preserves the placement of TikZ diagrams
WPS Writer SHALL preserve paragraph alignment for inline diagrams and retain floating placement, reference frames and wrapping for explicitly selected floating TikZ diagrams across Edit and Toggle. Only the captured target may be replaced. Failed or stale operations SHALL preserve the source and unrelated content.

#### Scenario: Reopen a moved image
- **WHEN** the user drags a wrapped picture and invokes Edit TikZ Image, Edit Equation or double-click
- **THEN** the editor loads the selected diagram and saving replaces it at that placement with the compiled dimensions

#### Scenario: Edit and move floating source
- **WHEN** the user toggles a wrapped image to source, edits or moves the resulting text box, and toggles it again
- **THEN** the new picture reflects the current code and layout without replacing neighboring text

#### Scenario: Keep unrelated or failed selections intact
- **WHEN** the selection also contains ordinary images or compilation fails or the captured source changes during editing
- **THEN** ordinary images, changed targets and failed items remain intact

#### Scenario: Insert and convert inline pictures
- **WHEN** a user inserts and toggles an inline diagram in a left, center or right aligned paragraph
- **THEN** the returned diagram stays inline and the paragraph retains its alignment

#### Scenario: Toggle from a caret inside multiline source
- **WHEN** the caret is inside a TikZ block spanning multiple paragraphs in WPS Writer
- **THEN** only the enclosing block is converted and other blocks in the same story are unchanged

### Requirement: Initial and returned Office diagram dimensions
Office integrations SHALL supply the initial width in points on TikZ session open. The bridge SHALL expose it in the session snapshot. On save the desktop SHALL return the selected width and height proportional to the rendered image.

#### Scenario: Edit a picture
- **WHEN** editing a floating or inline diagram, including a previously distorted picture
- **THEN** the initial width equals the selected picture's current displayed width and its old height does not determine the new aspect ratio

#### Scenario: Insert in a document or table
- **WHEN** Word or WPS Writer starts Insert TikZ Image in a paragraph or table cell
- **THEN** the initial width is one third of the current section page width less left and right margins, independent of cell width

#### Scenario: Insert in a presentation
- **WHEN** PowerPoint or WPS Slides starts Insert TikZ Image
- **THEN** the initial width is one third of the slide width

#### Scenario: Legacy client
- **WHEN** a host omits the initial width
- **THEN** the session still opens and the native rendered width applies until the user chooses a width

### Requirement: Multiline TikZ source fidelity
Office TikZ compilation and Desktop editing SHALL interpret CRLF, CR, LF and vertical tab as logical line breaks, preserving indentation, blank lines and literal TeX commands.

#### Scenario: Toggle a commented block
- **WHEN** a soft break ends a comment inside a selected picture
- **THEN** analysis returns original text and UTF-16 bounds and compilation receives LF-separated code including commands after the comment

#### Scenario: Reopen a legacy image
- **WHEN** Edit loads code containing Office paragraphs from a tag or PNG
- **THEN** each paragraph appears on its own line and saving preserves those lines

#### Scenario: Insert and toggle
- **WHEN** the user inserts multiline code and toggles the image to text and back
- **THEN** reopening shows the same logical lines

#### Scenario: Word removes multiline source
- **WHEN** a selected multiline block ends immediately before the final paragraph mark
- **THEN** the picture replaces only the selected source and no empty paragraph is added

### Requirement: Toggle LaTeX protects formulas inside complete tikzpicture blocks across all four Office and WPS hosts
**Toggle LaTeX** in Word, PowerPoint, WPS Writer, and WPS Presentation SHALL skip delimited expressions inside complete `\begin{tikzpicture}...\end{tikzpicture}` blocks and SHALL NOT convert full or partial `tikzpicture` selections as bare LaTeX. Protection SHALL cover `Ctrl+A`, highlights, carets inside TikZ, and `EqnTideTikZSource` boxes while keeping outer formulas, **Toggle TikZ**, and non-TikZ fast paths unchanged.

#### Scenario: Ctrl+A Toggle LaTeX converts outer formulas and leaves tikzpicture intact across all four hosts
- **WHEN** a document or slide text frame contains `Before $a$`, a `\begin{tikzpicture}` block with `\node at (0,0) {$x^2$};`, and `After $b$`, and the user selects all (`Ctrl+A`) and invokes **Toggle LaTeX** in Word, PowerPoint, WPS Writer, or WPS Presentation
- **THEN** `$a$` and `$b$` convert to equations
- **AND** `\node at (0,0) {$x^2$};` inside `tikzpicture` remains untouched so subsequent **Toggle TikZ** succeeds

#### Scenario: Collapsed caret inside a multiline tikzpicture block does not toggle formulas
- **WHEN** the user places a collapsed caret inside `$x^2$` on a paragraph within a multiline `\begin{tikzpicture}...\end{tikzpicture}` block (including blocks containing blank lines or inside a floating `EqnTideTikZSource` text box) and invokes **Toggle LaTeX**
- **THEN** the add-in leaves the `tikzpicture` code untouched and converts no equation

#### Scenario: Partial selection inside or crossing a tikzpicture boundary protects TikZ content
- **WHEN** the user highlights only `\node at (0,0) {$x^2$};` inside a `tikzpicture` block, or highlights from an outer formula `$a$` partway into a `tikzpicture` block, and invokes **Toggle LaTeX**
- **THEN** any outer formula fully inside the selection converts normally
- **AND** no formula or line inside the `tikzpicture` block is converted as delimited or bare LaTeX

#### Scenario: Caret and selections outside tikzpicture remain unchanged
- **WHEN** a story or text frame contains a `tikzpicture` block elsewhere (or contains no `tikzpicture`) and the user toggles a formula outside `tikzpicture` via selection or collapsed caret
- **THEN** the outer formula converts identically to existing behavior without corrupting the `tikzpicture` block
