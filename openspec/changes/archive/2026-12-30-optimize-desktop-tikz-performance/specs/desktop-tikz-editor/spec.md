# Spec Delta

## ADDED Requirements

### Requirement: Responsive TikZ source interaction
The desktop SHALL process edits in order and reuse unchanged source analysis and text layout when only the viewport or caret moves. It SHALL preserve input fidelity without adding a typing delay or a frame cap.

#### Scenario: Scroll through a settled long document
- **WHEN** the user scrolls a 5,000-line figure and moves the caret at fixed width, fonts, scale and theme after layout settles
- **THEN** scrolling and caret motion cause zero full source scans and zero full document layouts
- **AND** the visible numbers, wrapped indentation, active line and hit targets remain aligned

#### Scenario: Edit a multiline construct
- **WHEN** the user edits an option group spanning lines, commits Vietnamese text, toggles a block comment and undoes and redoes that action in code or template mode
- **THEN** the text, selection, highlighting and completion context agree with fresh analysis of the resulting document after each action
- **AND** each block action remains one undo step and typing starts no compilation

### Requirement: Responsive and current TikZ suggestions
The desktop SHALL reuse the ordered suggestions for an unchanged active token, source, caret and vocabulary. Editing ordinary drawing coordinates SHALL leave unrelated package and CWL vocabulary available without reloading or merging it again.

#### Scenario: Navigate an unchanged popup
- **WHEN** the user opens a broad command prefix with a large imported CWL file, moves the highlight, scrolls the list and leaves it open across redraws
- **THEN** the editor performs at most one candidate search and ordering for that unchanged context
- **AND** all matches remain reachable and accepting the highlighted entry edits the correct token

#### Scenario: A vocabulary change arrives while editing
- **WHEN** a definition changes, a CWL import or removal succeeds, or package discovery completes after a template change
- **THEN** the next applicable suggestions reflect the current figure and dependencies, exclude removed entries with no remaining provider and retain existing priority
- **AND** the editor continues to accept input during discovery and suppresses suggestions during active IME composition

### Requirement: Interruptible high-resolution preview delivery
The desktop SHALL keep interaction and Stop available during background preview preparation. Cancelled or superseded jobs SHALL have no effect on the current image, export destination or Office document.

#### Scenario: Cancel during image preparation
- **WHEN** a large raster is being prepared after TeX exits and the user types in the code pane and presses Stop before delivery
- **THEN** the edit is retained, Stop takes effect without waiting on the UI thread for pixel processing and the cancelled result is discarded
- **AND** a subsequent Preview can succeed without a late result replacing it

#### Scenario: Preserve the source and export quality
- **WHEN** a successful preview exceeds the display texture limit and the user saves the matching PNG or returns it to Office
- **THEN** the displayed preview fits the renderer limit and retains the original aspect ratio
- **AND** saving retains the original tagged PNG, pixel dimensions, DPI and proportional Office sizing without a second compilation

### Requirement: Efficient TikZ preview navigation
The desktop SHALL reuse the displayed image during pan and zoom while the image and rendering context remain valid. Navigation alone SHALL cause no TeX run, PNG decode, image resampling or preview texture upload.

#### Scenario: Pan and zoom a high-DPI preview
- **WHEN** the user drags the preview, zooms repeatedly with Ctrl+Wheel between 20% and 400% and then resets zoom
- **THEN** movement follows the pointer within the existing bounds, zoom stays anchored until clamped and the header agrees with the displayed zoom
- **AND** reset returns to centered 100% zoom, the final zoom persists and the Office width is unchanged

### Requirement: Bounded TikZ workspace resources
The desktop SHALL return to the active renderer's idle policy after interaction and release obsolete preview and completion resources. Retained work and image storage SHALL remain bounded across repetitions of the same workload.

#### Scenario: Return to idle or leave the tab
- **WHEN** input, background jobs, tooltips and animations settle with TikZ focused, unfocused or hidden behind another tab
- **THEN** TikZ schedules no continuous redraws, file scans or probe launches and respects the current caret policy
- **AND** returning to the same figure restores its draft, selection, undo history and matching preview without triggering TeX

#### Scenario: Replace the preview repeatedly
- **WHEN** the same fixed set of figures and dependencies is cycled through repeated successful, failed and cancelled previews and tab changes
- **THEN** after each cycle settles, live preview images, pending jobs and suggestion results do not accumulate with the number of cycles
- **AND** opening a different figure cannot restore a previous figure's undo history or suggestions

### Requirement: Comparable TikZ performance evidence
Desktop performance reports SHALL compare matched release builds with equivalent inputs and verified outcomes. Reports SHALL distinguish UI latency, rendering work, external compiler time, idle activity and memory consumption.

#### Scenario: Compare an optimization against the baseline
- **WHEN** a TikZ performance comparison is reported
- **THEN** it identifies revisions, environment, actual renderer, scale, fixture, valid repetitions and input delivery, and separates editing, completion, scrolling, preview delivery, navigation and idle intervals
- **AND** it reports latency percentiles, frame intervals, CPU per logical core, peak and settled memory and available GPU evidence, marking unavailable measurements explicitly
- **AND** runs with missing edits, lost travel, altered output quality or interrupted input cannot count as savings
