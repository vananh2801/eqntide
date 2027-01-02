# office-document-equations Specification

## Purpose

Defines Word and WPS Writer equation editing: baseline diagnostics, double-click editing, inline formatting, insert shortcut, display toggle, and WPS OLE insertion.

## Requirements

### Requirement: Baseline measurements identify geometry and provenance
Diagnostic output SHALL identify each equation, source document, producing engine, insertion path, host/platform version, surrounding text font/size, equation font/size, displayed dimensions, source frame dimensions, scale, renderer depth when known, and effective vertical position. Raw and normalized values SHALL retain units and provenance; unknown values SHALL remain explicitly unavailable.

#### Scenario: Extract a saved EqnTide document
- **WHEN** a saved DOCX and its matching generation manifest are analyzed
- **THEN** the report associates equations with their source rows and records geometry, position, font context, and scale without overwriting the source document

#### Scenario: Inspect a native MathType document without baseline metadata
- **WHEN** a reference DOCX does not expose an authoritative equation baseline depth
- **THEN** the report marks that depth unavailable and retains the measurable placement data
- **AND** it does not treat image ink bounds or a missing position attribute as a known baseline

#### Scenario: Inspect WMF reference geometry
- **WHEN** a DOCX references a WMF preview with a valid placeable header
- **THEN** the diagnostic preserves its bounding rectangle, units-per-inch, and checksum and normalizes physical dimensions to points for displayed scale
- **AND** invalid, missing, or device-dependent physical metadata remains unknown with a stated reason rather than an assumed pixel density or baseline

### Requirement: Calibration corpus isolates size and structure effects
The diagnostic corpus SHALL use stable case identifiers and controlled baseline markers across Word and WPS, several inline structures, and multiple sizes so host, font, equation size, scaling, and insertion path are independently comparable. Multi-row matrices and `\begin{aligned}` systems (2+ rows) SHALL be excluded from corpus requirements and baseline gating.

#### Scenario: Compare small and large fractions
- **WHEN** the same fraction case is collected at 12pt and 72pt with fixed host and text font
- **THEN** the measurements distinguish size-dependent placement drift from equation depth and image scale

#### Scenario: Text and equation use different sizes
- **WHEN** a 24pt equation is inserted in 72pt text
- **THEN** the report retains both sizes separately and does not substitute the continuation size for equation rendering size

#### Scenario: Exclude multi-row matrices and aligned systems from baseline gating
- **WHEN** a diagnostic run prepares the controlled core corpus or encounters a multi-row matrix or `\begin{aligned}` system of equations in historical or supplied documents
- **THEN** those multi-row structures are not required for core baseline collection and are excluded from model fitting, MathType baseline parity, and cross-host display acceptance
- **AND** any historically collected or supplied multi-row cases are explicitly labeled out-of-scope rather than failing acceptance

### Requirement: Observed baseline error uses calibrated coordinates
Measured error SHALL use an explicit coordinate direction, physical units, measurement method, and uncertainty. Screen pixels SHALL require a known scale conversion. Exported PDF measurements SHALL be identified separately from screen observations. Glyph or image ink edges alone SHALL NOT be represented as the mathematical baseline.

#### Scenario: Compare host PDF output
- **WHEN** baseline reference coordinates can be established in a host-exported PDF
- **THEN** the report records signed equation-to-text baseline error in points with the measurement uncertainty and links the corresponding case

#### Scenario: Only an uncalibrated screenshot exists
- **WHEN** a screenshot has no reliable zoom or physical scale calibration
- **THEN** it can support qualitative inspection but is excluded from numerical coefficient fitting

### Requirement: Cross-host acceptance separates stored correctness and display tolerance
Stored DOCX correctness SHALL remain separate from display tolerance. For unscaled EqnTide insertion under the common Word policy, expected position SHALL be `-round(depth_pt * 2)` OOXML half-points. A stored mismatch SHALL fail independently of display agreement. Intended scaling/manual placement SHALL retain its recorded expected state.

#### Scenario: Display agreement hides a stored half-point error
- **WHEN** the common policy requires -39 half-points but the DOCX stores -38 half-points
- **THEN** stored-position correctness fails even if both applications render that same stored file within the display tolerance

### Requirement: Cross-host display differences have explicit project limits
Numerical acceptance for in-scope inline equations SHALL require max extreme <=0.5pt and median representative <=0.25pt, inclusive, in physical points. Multi-row matrices and `\begin{aligned}` systems (2+ rows) SHALL be excluded as out-of-scope. Limits SHALL be labelled project criteria, not app specs, quantum, or fitted offsets, and claims SHALL name tested cases/hosts.

#### Scenario: Matching output differs within project limits
- **WHEN** a calibrated host-pair group has per-equation absolute vertical differences of 0pt and 0.5pt with uncertainty that does not cross the boundaries
- **THEN** its maximum of 0.5pt and median of 0.25pt satisfy the inclusive numerical limits
- **AND** compatibility still requires its independent stored-data, content and formatting checks

#### Scenario: One numerical limit is exceeded
- **WHEN** either a group's maximum exceeds 0.5pt or its median exceeds 0.25pt
- **THEN** that group fails numerical acceptance even if a pooled aggregate across other sizes or paths passes

### Requirement: Cross-host differences use an identified measurement method
Baseline comparison SHALL use equation-to-body offsets, with their absolute difference as both per-equation statistics. Vector comparison SHALL require matching topology/points and validated transforms, relative to matching body origins: extreme = max(abs(point differences)); representative = abs(median(signed point differences)). Reports SHALL identify the method and SHALL NOT claim absolute baseline accuracy or screen equivalence from vector agreement.

#### Scenario: Vector comparison has no absolute baseline reference
- **WHEN** corresponding equation vector topology/control points and body-text origins are established in native Word/WPS PDFs but the intrinsic baseline is unknown
- **THEN** the report may assess cross-export compatibility using the per-equation extreme and representative point differences and the project limits
- **AND** it leaves absolute baseline accuracy and screen compatibility unassessed

### Requirement: Cross-host aggregation preserves equation weighting and coverage
Each in-scope equation SHALL contribute one extreme and one representative value regardless of its path/point count. Results SHALL be grouped by host pair/build, path, size, font/style and intended scale; pooled summaries SHALL NOT conceal failed or missing groups. Baseline/vector methods and PDF/screen observations SHALL remain separate. The normative median SHALL aggregate equation representatives, not pooled points.

#### Scenario: Complex outlines would dominate a point-weighted result
- **WHEN** matched equations contain different numbers of vector control points
- **THEN** each equation contributes its extreme once to the group's maximum and its representative once to the group's median
- **AND** additional points or passing groups cannot mask a failing group

### Requirement: Numerical tolerance does not excuse content or formatting damage
Compatibility SHALL require independent checks for formula content, requested size, surrounding font/continuation properties, clipping and overlap even when numerical differences pass. Reports SHALL retain line/page changes and visually review unexpected reflow.

#### Scenario: Numerical differences pass but content is damaged
- **WHEN** the measured differences satisfy the project limits but a formula is missing, clipped, overlapped or followed by incorrectly formatted text
- **THEN** the affected independent check fails and the result is not reported as compatible

### Requirement: Cross-host assessment retains uncertainty and missing evidence
Assessment SHALL retain units, transforms, case mapping, provenance and known uncertainty/resolution. Missing calibration or correspondence SHALL yield an unassessed numerical result. Known uncertainty straddling a limit SHALL yield an inconclusive result. Limits SHALL NOT increase by adding quantum or uncertainty.

#### Scenario: A measurement straddles the acceptance boundary
- **WHEN** known measurement uncertainty places a numerical result on both sides of an acceptance limit
- **THEN** the assessment reports that result as inconclusive and requests sufficient evidence rather than increasing the limit

#### Scenario: Evidence is only qualitative
- **WHEN** a case has no calibrated physical scale or reliable point correspondence
- **THEN** it remains numerically unassessed rather than receiving an assumed zero difference

### Requirement: Baseline comparison reports host rounding and held-out error
The analysis SHALL compare geometry-only placement with the current host behavior and candidate scale/offset models. It SHALL report Word and WPS results separately, separate WPS insertion paths, expose rounding effects, and evaluate candidates on cases excluded from fitting. Model fitting and held-out evaluation SHALL exclude multi-row matrices and `\begin{aligned}` systems of equations. Insufficient measurements SHALL produce an incomplete result rather than a claimed calibration.

#### Scenario: Compare WPS interactive and batch placement
- **WHEN** matching formulas are inserted interactively and through batch Toggle TeX
- **THEN** the report shows requested, host-observed, and saved positions separately and identifies any quantization difference

#### Scenario: Reference host is unavailable
- **WHEN** native MathType or a target host cannot be run
- **THEN** available analysis still completes with a coverage manifest showing the missing reference cells
- **AND** the report does not claim validation for the missing cells

### Requirement: Diagnostics preserve production and continuation behavior
Baseline collection SHALL be opt-in and SHALL preserve source documents. It SHALL NOT change normal equation placement constants, renderer layout, image dimensions, font continuation, or presentation behavior. Recommendations to change production placement SHALL cite measured evidence and identify their validated host coverage.

#### Scenario: Measure an insertion and reopen it
- **WHEN** an equation is inserted, edited, toggled, saved, reopened, and examined for baseline drift
- **THEN** the diagnostic records the observations without modifying the original file
- **AND** the verification includes text continuation size, bold/italic, and existing following text as regression checks

### Requirement: Baseline modeling is independently implemented from output evidence
The baseline model SHALL be independently implemented from measured application outputs and publicly documented format parameters. MathType-created samples SHALL serve as output references. This workflow SHALL NOT obtain, extract, copy, translate, or use MathType source code, template macro code, decompiled binaries, or internal algorithms to implement the model.

#### Scenario: User provides a MathType-created document
- **WHEN** the user supplies an existing DOCX typed with MathType and optionally its host-exported PDF
- **THEN** the diagnostic inventories observable equation geometry and placement without modifying the source or extracting application code
- **AND** missing metadata and controlled test cases are identified separately

#### Scenario: Report recommends a coefficient
- **WHEN** the analysis recommends a baseline scale or offset coefficient
- **THEN** its provenance identifies the measurements or publicly documented format parameters supporting the independent model
- **AND** no MathType implementation code is a dependency or implementation input

### Requirement: Selecting an equation in WPS Writer preserves the active Ribbon tab
WPS Writer (`addins/wps-docs/`) SHALL NOT automatically switch or focus the `TabEqnTide` Ribbon tab when the user selects an EMF picture, MathType OLE equation, or native OMML equation, nor upon add-in initialization. Selection change listeners SHALL continue to validate active action ownership and repair reopened MathType field-end baseline formatting without altering the active Ribbon tab.

#### Scenario: Selecting an equation picture in WPS Writer leaves the current Ribbon tab active
- **WHEN** the user selects an EqnTide EMF picture or MathType OLE equation in WPS Writer on Linux or Windows
- **THEN** the add-in does not invoke `ribbon.ActivateTab("TabEqnTide")`
- **AND** existing selection-safety checks and reopened field-end baseline repair still execute normally

### Requirement: Double-clicking MathType OLE or EMF equation pictures opens EqnTide on supporting hosts
WPS Writer (Linux and Windows), Microsoft Word (Windows), and Microsoft PowerPoint (Windows) SHALL intercept double-clicks on supported MathType OLE or standalone EMF/tagged equation pictures, cancel default host activation, and launch the Edit Equation workflow asynchronously without blocking the mouse event handler.

#### Scenario: Double-clicking a MathType OLE equation on Linux WPS Writer opens EqnTide
- **WHEN** a user double-clicks a single `Equation.DSMT4` inline equation in WPS Writer on Linux
- **THEN** the add-in cancels WPS's default double-click behavior (`ApiEvent.Cancel = true`)
- **AND** launches the Edit Equation session asynchronously to open the equation in EqnTide Desktop

#### Scenario: Double-clicking a MathType OLE equation in Word or Windows WPS Writer without MathType opens EqnTide
- **WHEN** a user double-clicks a single `Equation.DSMT4` inline equation in Microsoft Word or WPS Writer on Windows and no local MathType OLE server is installed
- **THEN** the add-in cancels the host's default OLE activation so no missing-server error dialog appears
- **AND** launches the Edit Equation workflow to edit the equation in EqnTide Desktop

#### Scenario: Double-clicking a standalone EMF equation picture opens EqnTide even when MathType is installed
- **WHEN** a user double-clicks a standalone EMF equation picture (not an OLE object) in Microsoft Word or WPS Writer, regardless of whether MathType is installed
- **THEN** the add-in cancels the default picture formatting action
- **AND** opens the equation in EqnTide Desktop

### Requirement: Native OMML, prose, ordinary pictures, and busy states are not intercepted by double-click
Double-click handlers SHALL leave native OMML equations, ordinary text, ordinary non-equation pictures, non-equation OLE objects, and multi-object selections untouched (`Cancel = false`). When an equation editing or batch toggle action is already in progress, double-click handlers SHALL NOT start a concurrent session or corrupt the in-flight action.

#### Scenario: Double-clicking a native OMML equation keeps native host editing
- **WHEN** a user double-clicks inside or on a native Office Math (OMML) equation in Microsoft Word or WPS Writer
- **THEN** the add-in leaves `Cancel` as `false` and does not open EqnTide Desktop

#### Scenario: Double-clicking ordinary text or an ordinary picture does not trigger EqnTide
- **WHEN** a user double-clicks regular text, an ordinary non-equation image, or an unrelated OLE object (such as an embedded spreadsheet)
- **THEN** the add-in exits via a fast path without inspecting full document XML, leaves `Cancel` as `false`, and lets the host perform its native double-click action

#### Scenario: Double-clicking an equation while another action is busy does not open a duplicate session
- **WHEN** an equation conversion or editing session is already active and the user double-clicks an equation
- **THEN** the add-in does not launch a second concurrent editing session

### Requirement: Local MathType installation takes priority for MathType OLE double-clicks on Windows
When a local MathType OLE server is installed on Windows, double-clicking a MathType OLE equation (`Equation.*` / `MathType*`) in Microsoft Word or WPS Writer SHALL yield to MathType (`Cancel = false`) without modifying Windows Registry registrations. Users SHALL remain able to edit those equations with EqnTide via the `Edit Equation` Ribbon command.

#### Scenario: MathType OLE double-click yields to MathType when MathType is installed on Windows
- **WHEN** a local MathType COM/OLE server for the equation's `ProgID` is registered with an existing server executable on Windows and the user double-clicks an `Equation.DSMT4` equation in Microsoft Word or WPS Writer
- **THEN** the add-in leaves `Cancel` as `false` so MathType handles the double-click
- **AND** EqnTide does not modify `HKCR\Equation.DSMT4` or any MathType registry keys

#### Scenario: Stale MathType registry entry without an existing server executable does not block EqnTide
- **WHEN** a Windows registry entry for `Equation.DSMT4` points to an executable path that does not exist on disk
- **THEN** EqnTide treats the MathType OLE server as unavailable and intercepts the double-click to open EqnTide Desktop

### Requirement: Authenticated bridge host-capability endpoint reports MathType OLE availability
The local bridge (`eqntide-bridge`) SHALL expose an authenticated `GET /host/capabilities` endpoint returning JSON containing `mathtype_ole_installed` (`boolean`). On non-Windows platforms it SHALL return `false`; on Windows it SHALL probe read-only COM class registration for `Equation.DSMT4` and verify the registered server executable exists on disk, caching the result for a bounded interval so WPS Writer on Windows can synchronize MathType priority before double-click events occur.

#### Scenario: Authenticated capability check reports MathType availability
- **WHEN** an authenticated client sends `GET /host/capabilities` with a valid `X-EqnTide-Token`
- **THEN** the bridge responds with HTTP `200` and JSON `{"mathtype_ole_installed": <bool>}`
- **AND** on Linux the reported value is `false`

### Requirement: Inline insertion preserves text continuation formatting
Word and WPS Writer SHALL preserve supported, unambiguous font family, size, bold, and italic from the insertion caret for text typed after a successful desktop equation insertion. The continuation caret SHALL use normal baseline position with subscript and superscript disabled.

#### Scenario: Continue a 72pt sentence after inserting a fraction
- **WHEN** the user types `Tìm ` at 72pt, opens Insert Equation, enters `\dfrac{1}{2}`, saves with Ctrl+S, and types more text
- **THEN** the added text remains 72pt with the captured font family, bold, and italic
- **AND** the caret is after the equation and new text uses the normal baseline

#### Scenario: Insert between existing text
- **WHEN** the user inserts an inline equation between existing text runs with different formatting
- **THEN** text typed immediately after insertion uses the formatting captured at the original caret
- **AND** pre-existing text and paragraph formatting outside the insertion remain unchanged

### Requirement: Equation size is independent of continuation size
Word and WPS Writer SHALL restore the captured continuation size regardless of the equation size selected in the desktop editor.

#### Scenario: Change equation size before saving
- **WHEN** the original insertion caret is 72pt and the user changes equation size to 24pt in the editor before saving
- **THEN** the inserted equation uses the requested equation size and subsequently typed prose remains 72pt

### Requirement: Editing restores surrounding prose formatting
After replacing an existing inline equation, Word and WPS Writer SHALL restore continuation formatting from adjacent plain text in the same paragraph, preferring preceding text and then following text. If neither exists, they SHALL use valid paragraph text defaults. Equation baseline and font properties SHALL NOT determine prose continuation formatting.

#### Scenario: Edit an equation after large prose
- **WHEN** the user edits an existing inline equation preceded by 72pt prose and saves
- **THEN** continued typing after the replacement remains 72pt with that prose's supported font properties

#### Scenario: Equation starts a paragraph
- **WHEN** an edited equation has no preceding plain text but is followed by 24pt prose in the same paragraph
- **THEN** continuation uses the following prose's supported font properties

#### Scenario: Equation occupies its own paragraph
- **WHEN** an edited equation has no adjacent plain text in its paragraph
- **THEN** continuation uses valid paragraph text defaults with normal baseline

### Requirement: Continuation formatting belongs to one session
Captured continuation formatting SHALL apply only to its originating document and equation session. Unsupported or ambiguous properties SHALL be omitted without blocking successful insertion. Cancellation, failure, and supersession SHALL discard the captured formatting.

#### Scenario: Cancel and insert in a different context
- **WHEN** the user cancels a session opened at 72pt and opens a new one at 24pt
- **THEN** saving the new session restores 24pt and does not reuse the cancelled session's formatting

#### Scenario: A font property is unavailable
- **WHEN** the host cannot supply a valid font property for the captured context
- **THEN** insertion still completes and no invalid property value is applied to the caret

### Requirement: Toggle TeX preserves continuation formatting
Word and WPS Writer SHALL preserve the original prose continuation size and supported font properties after successful single or batch Toggle TeX conversion. Restoring caret formatting SHALL NOT change existing surrounding text or a highlighted selection.

#### Scenario: Toggle LaTeX at 72pt into a formula
- **WHEN** a user toggles a 72pt LaTeX expression into a formula and continues typing after the formula
- **THEN** the newly typed prose remains 72pt instead of inheriting 13pt from the imported package

#### Scenario: Toggle a selected formula into LaTeX
- **WHEN** a user toggles an equation surrounded by 72pt prose into LaTeX and continues typing at a collapsed caret
- **THEN** continuation retains the surrounding prose formatting

#### Scenario: Complete a batch toggle
- **WHEN** a batch toggle leaves the caret collapsed after a converted item
- **THEN** continuation uses that item's captured text context
- **AND** surrounding text keeps its existing formatting

### Requirement: Insert Equation tolerates host document wrappers
WPS Writer SHALL open the desktop editor for Insert Equation when the host returns different JavaScript wrappers referring to the same active document.

#### Scenario: ActiveDocument returns fresh wrappers
- **WHEN** the user clicks Insert Equation and successive host document wrappers identify the same document
- **THEN** the add-in opens the equation session and launches the desktop editor

### Requirement: Continuation formatting survives caret re-entry
Inline MathType insertion SHALL persist the source prose font properties on the document's equation carrier run, independently of its image dimensions and baseline. Returning to the equation boundary after navigation or reopening SHALL inherit the persisted prose properties.

#### Scenario: Navigate left and right after inserting without typing
- **WHEN** a user inserts an inline equation after 72pt prose, types nothing, moves left of the equation, and moves right again
- **THEN** text typed after the equation retains 72pt and the source bold and italic values

#### Scenario: Return from a 13pt paragraph below
- **WHEN** a user moves from a following 13pt paragraph back to the end of the 72pt equation paragraph
- **THEN** subsequent text uses the persisted 72pt context
- **AND** the following paragraph remains 13pt

#### Scenario: Save and reopen before continuing
- **WHEN** a user saves and reopens a document after inserting a 72pt inline equation
- **THEN** the document retains explicit 72pt prose properties on the equation carrier run without changing its image size or baseline

#### Scenario: Type the first letter after crossing an inserted equation in WPS Writer
- **WHEN** a WPS Writer user inserts an inline MathType equation with nonzero depth in normal prose, presses Left then Right across it, and types a letter
- **THEN** the first letter SHALL have a font position of zero points and retain the source prose font family, size, bold and italic
- **AND** the equation keeps its alignment and adjacent text and paragraph marks retain their formatting

On WPS Writer 12.1.2.29182, immediate typing passed even on the affected release. The regression check must inspect the first typed character after keyboard navigation. In the native fraction fixture, the picture retained −14pt while the first letter had 0pt. WPS can reconstruct the hidden field terminator when opening a document saved before any letter was typed. Record that bare-equation reopen case separately from a save after typing (see `docs/OFFICE_ADDIN_NATIVE_TESTS.md`).

#### Scenario: WPS exposes an EMBED field before it exposes the inline shape
- **WHEN** WPS imports the inline MathType equation as a verifiable EMBED field but its shape collection is still empty
- **THEN** typing immediately or after one Left and one Right produces ordinary prose at 0pt
- **AND** the equation retains its own vertical position and arrow traversal needs no extra keystroke

#### Scenario: WPS inserts immediately before intentionally shifted prose
- **WHEN** the user inserts in normal prose immediately before a raised or lowered suffix, crosses the new equation with Left then Right, and types a letter
- **THEN** only the newly typed letter takes the normal prose baseline
- **AND** the suffix and paragraph mark retain their original formatting after typing and after saving and reopening

#### Scenario: WPS exposes an ambiguous or adjacent field
- **WHEN** the import cannot identify exactly one complete MathType field inside its own inserted range
- **THEN** the add-in uses the verified insertion endpoint for caret placement and preserves the formatting of adjacent fields, objects and prose

### Requirement: Equation rendering size follows the source context
Word SHALL send an explicit source font size when converting LaTeX to an equation. Each formula in a batch SHALL use its own source range size. New inline insertion at a text size boundary SHALL prefer preceding text in the same paragraph, matching WPS, while preserving the separately captured continuation format.

#### Scenario: Toggle 72pt LaTeX
- **WHEN** the user toggles a 72pt LaTeX expression into an equation in Word
- **THEN** the conversion request specifies 72pt and the resulting equation is rendered at that size

#### Scenario: Insert between large left text and small right text
- **WHEN** the caret is between 72pt text on the left and 13pt text on the right in the same paragraph and the user inserts an equation
- **THEN** the equation editor opens with 72pt rendering size
- **AND** existing right-side text remains 13pt

#### Scenario: Toggle several source sizes
- **WHEN** a Word selection contains separate LaTeX formulas at 24pt and 72pt
- **THEN** each formula is converted using its own source size

### Requirement: Baseline correction is limited to owned equation operations
Word and WPS Writer SHALL limit baseline correction to the verified equation carrier and continuation caret of a successful EqnTide operation. Navigation and document events SHALL preserve intentional raised or lowered text, subscript, superscript and pre-existing paragraph formatting outside that operation. Nonzero position alone SHALL NOT authorize correction.

#### Scenario: Navigate past intentionally raised or lowered prose
- **WHEN** the user clicks or moves the caret after ordinary text with an intentional positive or negative font position
- **THEN** the text and its paragraph retain their original position and supported font properties
- **AND** the add-in does not change content solely because a selection or document event occurred

#### Scenario: Type or navigate in ordinary superscript and subscript
- **WHEN** the user works in ordinary superscript or subscript text without a pending EqnTide operation
- **THEN** the existing characters and typing format remain unchanged by the add-in

#### Scenario: Insert next to existing raised text
- **WHEN** a successful equation insertion is followed by pre-existing raised or lowered text in the same paragraph
- **THEN** the continuation caret uses the captured prose family, size, bold and italic with a normal baseline
- **AND** the pre-existing following text and paragraph mark retain their original formatting

#### Scenario: Finish a failed or cancelled operation
- **WHEN** an EqnTide operation fails, is cancelled or is superseded
- **THEN** its baseline-correction authority ends and cannot affect later typing or another document

#### Scenario: Host does not expose imported equation handles
- **WHEN** the equation package is successfully inserted but the host has not exposed its shape or native equation handle
- **THEN** the available package baseline and persisted continuation properties are retained
- **AND** the add-in does not scan or normalize unrelated text to compensate for the missing handle

### Requirement: WPS Writer bare-equation reopen preserves 0pt typing baseline on caret re-entry
When a WPS Writer document containing a bare inline MathType equation (saved before typing any following character) is closed and reopened on Windows or Linux, crossing the equation boundary with `Left`, `Right`, `Space`, and typing text SHALL produce ordinary prose at `0pt` baseline with the equation's persisted prose font size, while leaving the equation's own baseline offset and any unrelated intentionally raised or lowered text unchanged.

#### Scenario: Reopen a bare 72pt inline equation and type after Left, Right, Space
- **WHEN** a user inserts a 72pt MathType fraction in WPS Writer, saves and closes the document without typing after it, reopens the document, places the caret flush right of the equation, presses `Left`, `Right`, `Space`, and types text
- **THEN** the newly typed text has `Font.Position = 0` and `Font.Size = 72`
- **AND** the equation keeps its own stored negative baseline offset

#### Scenario: Reopened document with intentional raised or lowered prose remains untouched
- **WHEN** a user reopens a WPS Writer document containing ordinary `+3pt`/`-3pt` prose, subscript/superscript, or a `+3pt` suffix after an equation and navigates across it
- **THEN** the intentional raised/lowered text, suffixes, and paragraph formatting retain their exact positions and properties

### Requirement: Fixed Word shortcut
On supported Windows keyboard layouts Word SHALL use only Ctrl+Alt+Q for Insert Equation with no Desktop configuration or secondary shortcut.

#### Scenario: EqnTide only
- **WHEN** the key is free and MathType is absent from Word
- **THEN** Ctrl+Alt+Q opens the normal EqnTide insertion workflow in the current document

#### Scenario: MathType present
- **WHEN** Word loads MathType and Ctrl+Alt+Q is free or already assigned to MathType
- **THEN** the key opens MathType alone, including before its first Inline command
- **AND** the EqnTide Ribbon remains available

### Requirement: Safe ownership
The add-in SHALL preserve competing assignments and limit temporary bindings to its own template.

#### Scenario: Occupied or uncertain
- **WHEN** a competing binding exists or availability cannot be verified
- **THEN** EqnTide leaves the existing key untouched

#### Scenario: Unload
- **WHEN** the template unloads
- **THEN** only its own matching registration is released

### Requirement: Display LaTeX delimiters toggle to centered standalone MathType equations
When toggling LaTeX expressions delimited by `$$...$$` or `\[...\]` into MathType equations in Microsoft Word or WPS Writer, the add-in SHALL place each converted equation on a centered paragraph with zeroed first-line indentation and trim redundant surrounding horizontal whitespace. Expressions delimited by `$...$`, `\(...\)`, or bare LaTeX selections SHALL remain inline without altering their paragraph alignment.

#### Scenario: Standalone display formula on a left-aligned or indented paragraph
- **WHEN** a paragraph contains only `$$x^2 + 1 = 0$$` or `\[\frac{a}{b}\]` (with optional surrounding spaces or tabs) and has left alignment and a first-line indent, and the user invokes Toggle LaTeX
- **THEN** the formula converts to a MathType equation on that paragraph
- **AND** the paragraph alignment becomes centered with first-line indentation set to zero and redundant surrounding spaces removed

#### Scenario: Inline formula preserves inline placement and paragraph alignment
- **WHEN** a paragraph contains `$x + 1$` or `\(x + 1\)` (alone or with prose) and the user invokes Toggle LaTeX
- **THEN** the formula converts to an inline MathType equation in place
- **AND** the paragraph alignment and indentation remain unchanged

### Requirement: Display LaTeX mixed with prose splits onto its own centered paragraph
When a `$$...$$` or `\[...\]` formula shares a paragraph with preceding text, following text, or both in Microsoft Word or WPS Writer, Toggle LaTeX SHALL split the paragraph so the converted MathType equation occupies its own centered paragraph while the preceding and following prose retain their original paragraph alignment and indentation.

#### Scenario: Display formula surrounded by prose on the same line
- **WHEN** a left-aligned or justified paragraph contains `Ta có $$x^2 + 1 = 0$$ suy ra` and the user invokes Toggle LaTeX
- **THEN** the content splits into three paragraphs: `Ta có` (retaining the original alignment and indentation), the MathType equation centered on its own paragraph with zeroed first-line indent, and `suy ra` (retaining the original alignment and indentation)
- **AND** boundary spaces immediately adjacent to the split points are trimmed

#### Scenario: Display formula at the start or end of a prose paragraph
- **WHEN** a paragraph contains `$$a = b$$ suy ra` or `Ta có \[a = b\]` and the user invokes Toggle LaTeX
- **THEN** the paragraph splits only between the formula and the prose
- **AND** no spurious empty paragraph is created on the side without prose

#### Scenario: Batch selection containing multiple or adjacent display formulas
- **WHEN** a user highlights a range containing mixed inline and display formulas (such as `Cho $x>0$, ta có $$x^2=1$$ và \[y=2\]`) or adjacent display formulas (`$$a=1$$ $$b=2$$`) and invokes Toggle LaTeX
- **THEN** every inline formula converts inline and every display formula converts onto its own centered paragraph
- **AND** earlier formulas in the selection are not shifted or corrupted by later paragraph splits, and adjacent display formulas produce separate centered paragraphs without blank lines between them

### Requirement: Collapsed caret detection spans multi-paragraph display LaTeX blocks
When the user places a collapsed caret inside a multi-paragraph `$$...$$` or `\[...\]` expression separated by single paragraph breaks in Microsoft Word or WPS Writer and invokes Toggle LaTeX, the add-in SHALL detect the full enclosing display formula across contiguous non-empty paragraphs within the same story and table cell (bounded by the scanner span limit) and convert it into a single centered MathType equation.

#### Scenario: Caret placed inside a multi-line display formula
- **WHEN** a document contains `$$`, `\begin{cases} x+y=1 \\ x-y=0 \end{cases}`, and `$$` on consecutive paragraphs and the user places a collapsed caret on the middle paragraph and invokes Toggle LaTeX
- **THEN** the add-in detects the entire `$$...$$` span across those paragraphs
- **AND** replaces it with a single centered MathType equation

#### Scenario: Expansion stops at blank lines and table cell boundaries
- **WHEN** a collapsed caret sits near an unclosed `$$` separated from other paragraphs by a blank paragraph or a table cell boundary
- **THEN** caret expansion stops at the blank paragraph or table cell boundary
- **AND** unrelated paragraphs outside the boundary are neither scanned into the match nor modified

### Requirement: Centered MathType and display OMML equations toggle to unified `$$...$$` delimiters
When converting equations to LaTeX in Microsoft Word or WPS Writer, the add-in SHALL wrap every display/centerline equation in `$$...$$` and every inline equation in `$...$`. An equation SHALL be classified as centerline when it is a native display OMML equation (`oMathPara` / display type) OR when a MathType or inline OMML equation is the sole non-whitespace content of a paragraph that is centered or uses the `MTDisplayEquation` style.

#### Scenario: Centered standalone MathType equation converts to `$$...$$`
- **WHEN** a MathType equation is the sole content (aside from whitespace, tabs, or zero-width joiners) of a centered paragraph and the user invokes Toggle LaTeX
- **THEN** the equation converts to `$$<latex>$$`

#### Scenario: Display OMML or centered standalone OMML converts to `$$...$$`
- **WHEN** an OMML equation is a display equation (`oMathPara` / display type) or stands alone on a centered paragraph and the user invokes Toggle LaTeX
- **THEN** the equation converts to `$$<latex>$$`

#### Scenario: Standalone left-aligned equation or inline equation converts to `$...$`
- **WHEN** a MathType or inline OMML equation either shares a paragraph with prose or other equations, OR stands alone on a left-aligned paragraph, and the user invokes Toggle LaTeX
- **THEN** the equation converts to `$<latex>$`

#### Scenario: Mixed batch of inline and centered MathType and OMML equations
- **WHEN** a user selects a range containing both inline and centered MathType and OMML equations and invokes Toggle LaTeX
- **THEN** each centerline equation converts to `$$<latex>$$` and each inline equation converts to `$<latex>$` in a single batch action

### Requirement: Centerline equations preserve centered alignment after toggling to `$$...$$`
When Toggle LaTeX converts a centerline MathType or display OMML equation into `$$...$$` in Microsoft Word or WPS Writer, the add-in SHALL keep the resulting paragraph centered so display equations remain visually centered and round-trip cleanly.

#### Scenario: Round-trip display LaTeX to MathType and back to LaTeX
- **WHEN** a user toggles `$$x^2 + 1 = 0$$` or `\[x^2 + 1 = 0\]` into a centered MathType equation and then invokes Toggle LaTeX on that equation again
- **THEN** the equation converts back to `$$x^2 + 1 = 0$$` on a centered paragraph

#### Scenario: Display OMML retains centered alignment after replacement
- **WHEN** a native display OMML (`oMathPara`) equation in a paragraph with default left alignment is toggled to LaTeX
- **THEN** the resulting `$$<latex>$$` paragraph is centered rather than snapping back to left alignment

### Requirement: Display layout mutations preserve table structure, document boundaries, undo, and recovery safety
Paragraph splitting, centering, and display delimiter toggling in Microsoft Word and WPS Writer SHALL preserve table end-of-cell markers, final document paragraph marks, continuation font formatting, Word custom undo grouping, and WPS Writer source validation and rollback guarantees.

#### Scenario: Display formula toggled inside a table cell or at document end
- **WHEN** a user toggles a `$$...$$` or `\[...\]` formula (alone or with prose) inside a table cell or on the final paragraph of a document
- **THEN** the equation converts onto a centered paragraph inside that cell or at document end without removing table cell markers or corrupting adjacent cells

#### Scenario: Failed replacement restores original paragraph content and alignment
- **WHEN** inserting or replacing a display equation fails mid-transaction in Word or WPS Writer
- **THEN** recovery restores the original text, unsplit paragraph structure, and paragraph alignment without leaving orphaned paragraph breaks or partial replacements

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
