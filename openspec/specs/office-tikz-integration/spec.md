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
