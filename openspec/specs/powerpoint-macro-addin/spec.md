# powerpoint-macro-addin Specification

## Purpose

Defines the Microsoft PowerPoint global macro-enabled add-in (`EqnTide.ppam`), its Ribbon commands, MathType-compatible picture insertion and disabled native OMML editing, metadata round-tripping, LaTeX toggling, and Windows auto-load installation.

## Requirements

### Requirement: PowerPoint global add-in packages valid PresentationML, Ribbon UI, and VBA modules
The repository SHALL generate `addins/powerpoint/EqnTide.ppam` containing valid PresentationML parts, `customUI/customUI14.xml` defining the `EqnTideTab` Ribbon tab (including `onLoad` initialization), and an MS-OVBA compliant `ppt/vbaProject.bin` containing the standard macro module (`EqnTideMacros`) and application event class module (`EqnTideEvents`) whose project name (`EqnTide`) differs from its module names to avoid VBE namespace collisions.

#### Scenario: Generated PPAM passes structural and Ribbon callback validation
- **WHEN** `addins/powerpoint/build_ppam.py` builds `EqnTide.ppam` from `addins/powerpoint/EqnTide.bas` and `addins/powerpoint/EqnTideEvents.cls`
- **THEN** the archive contains `ppt/presentation.xml`, `ppt/vbaProject.bin`, and `customUI/customUI14.xml`
- **AND** `ppt/vbaProject.bin` extracts both `EqnTideMacros` and the `EqnTideEvents` class module with `Class=EqnTideEvents` in the `PROJECT` stream
- **AND** every Ribbon callback (`RibbonOnLoad`, `RibbonInsertEquation`, `RibbonEditEquation`, `RibbonToggleLatex`, `RibbonBatchConverter`) resolves to a matching `Public Sub` in `EqnTideMacros`

### Requirement: PowerPoint uses picture output and disables native OMML insertion and editing
The PowerPoint add-in SHALL use MathType-compatible EMF pictures with PNG fallback, round-trip MathML/LaTeX metadata and equation dimensions. It SHALL identify editing sessions with source_app "powerpoint" and request MathType output.

#### Scenario: Inserting or editing a picture equation
- **WHEN** the user invokes Insert Equation or edits an EqnTide picture or delimited LaTeX in PowerPoint
- **THEN** the session opens with MathType selected and saving produces a picture on the current slide

#### Scenario: OMML is unavailable in a PowerPoint session
- **WHEN** the desktop loads a PowerPoint session
- **THEN** it disables the OMML button with the tooltip "OMML insertion is not supported in PowerPoint."
- **AND** this restriction does not change the saved output preference or apply to standalone, Word or WPS Writer sessions

#### Scenario: Native OMML edit or save is attempted
- **WHEN** Edit Equation is invoked on an existing native equation
- **THEN** the macro reports that native OMML editing is unsupported and opens no session
- **WHEN** a PowerPoint session submits or receives OMML output
- **THEN** the bridge rejects the update with HTTP 422 and the add-in refuses to insert it before modifying the slide
- **AND** snapshot readback and OMML clipboard helpers are absent from the packaged VBA

### Requirement: PowerPoint Toggle LaTeX uses picture output
The add-in SHALL convert delimited LaTeX into MathType pictures and tagged picture equations into LaTeX, honoring escaped dollar signs and reporting invalid formulas.

#### Scenario: Shared OMML preference is active during Toggle LaTeX
- **WHEN** PowerPoint converts delimited LaTeX with OMML selected as the shared default
- **THEN** it requests picture output and performs no native OMML insertion

### Requirement: PowerPoint add-in launches Batch Converter and installs for auto-load on Windows
The PowerPoint Ribbon `Batch Converter` button SHALL launch `eqntide://open?tab=batch`, and Windows installation scripts and the NSIS installer SHALL deploy `EqnTide.ppam` to `%APPDATA%\Microsoft\AddIns\` and register `AutoLoad` under the user's PowerPoint `AddIns` registry key.

#### Scenario: Windows installer registers and unregisters PowerPoint add-in
- **WHEN** `scripts/install/install-addin.ps1` runs on Windows without `-Uninstall`, and later runs with `-Uninstall`
- **THEN** install copies `EqnTide.ppam` to `%APPDATA%\Microsoft\AddIns\EqnTide.ppam` and sets `Path` and `AutoLoad = 1` under `HKCU\Software\Microsoft\Office\16.0\PowerPoint\AddIns\EqnTide`
- **AND** uninstall removes both the `.ppam` file and the `EqnTide` PowerPoint `AddIns` registry key without removing third-party add-ins

### Requirement: PowerPoint Toggle LaTeX safely skips native OMML in mixed selections
When a user invokes Toggle LaTeX in Microsoft PowerPoint on a selection containing unsupported native OMML equations alongside EqnTide picture equations or delimited LaTeX, the add-in SHALL leave native OMML equations untouched without aborting or discarding queued conversions for supported targets.

#### Scenario: Mixed selection of EqnTide MathType pictures and native OMML converts all MathType pictures
- **WHEN** a user selects both EqnTide MathType picture shapes and one or more textboxes containing native OMML MathZones in PowerPoint and invokes Toggle LaTeX
- **THEN** all selected EqnTide MathType picture shapes convert to delimited LaTeX textboxes and any queued snippet batches flush normally
- **AND** the native OMML textboxes remain intact without raising an error or aborting the macro

#### Scenario: Selection containing only native OMML reports non-fatal informational guidance
- **WHEN** a user selects only native OMML equations (shapes or text cursor inside a MathZone) without supported MathType pictures or delimited LaTeX and invokes Toggle LaTeX
- **THEN** the add-in leaves the slide unchanged, displays an informational message noting that native OMML is unsupported in PowerPoint, and does not report a client error to the bridge

### Requirement: PowerPoint LaTeX-to-picture snapshotting handles initial run boundaries without subscript errors
During single and batch LaTeX-to-picture Toggle operations in Microsoft PowerPoint, capturing uniform formatting runs and deduplicating run boundaries SHALL NOT evaluate out-of-bounds array indices. Valid delimited LaTeX spans SHALL convert to equation pictures while unsupported text effects and multiline bulleted targets SHALL produce their explicit preflight decline messages rather than VBA `Subscript out of range`.

#### Scenario: Single and batch delimited LaTeX convert to pictures in PowerPoint
- **WHEN** a user invokes Toggle LaTeX in PowerPoint on a textbox containing one or more delimited LaTeX formulas (including Unicode prose, escaped dollar signs, or an invalid formula alongside valid formulas)
- **THEN** all valid delimited LaTeX formulas convert to tagged equation pictures without raising `Subscript out of range`
- **AND** invalid formulas remain intact and are counted as skipped/errors

#### Scenario: Unsupported text effects and multiline bullets report preflight declines instead of subscript errors
- **WHEN** a user invokes Toggle LaTeX in PowerPoint on a textbox with Font2 Shadow/effects or multiline bullets
- **THEN** the add-in declines destructive replacement with the explicit text-effect or multiline-bullet safety notice
- **AND** does not fail with `Subscript out of range`

### Requirement: PowerPoint intercepts double-clicks on EqnTide picture equations only
The PowerPoint add-in SHALL initialize its application event sink on `Auto_Open` and `RibbonOnLoad` and intercept `WindowBeforeDoubleClick` for single selected EqnTide-tagged picture shapes (`msoPicture` with valid EqnTide metadata). It SHALL cancel PowerPoint's default double-click action and launch `EditEquationMacro` while leaving MathType OLE objects, native OMML shapes, ordinary pictures, grouped/linked shapes, and text selections untouched (`Cancel = False`).

#### Scenario: Double-clicking an EqnTide picture shape opens EqnTide Desktop
- **WHEN** the user double-clicks a single EqnTide-tagged equation picture in PowerPoint Normal View
- **THEN** the event handler sets `Cancel = True` and invokes `EditEquationMacro` to edit the selected equation in EqnTide Desktop

#### Scenario: Double-clicking a MathType OLE object or ordinary shape yields to PowerPoint
- **WHEN** the user double-clicks a MathType OLE shape (`Equation.DSMT4`), native OMML textbox, ordinary picture, or grouped shape in PowerPoint
- **THEN** the event handler leaves `Cancel = False` so PowerPoint or MathType handles the double-click natively

### Requirement: PowerPoint deferred double-click Win32 timer traps errors and cleans up on unload
The PowerPoint add-in SHALL cancel any pending Win32 deferred double-click timer (`m_DeferredEditTimerId`) and release its application event sink in `Auto_Close` before unload, and SHALL guard the entire `DeferredDoubleClickEditTimer` Win32 `TIMERPROC` callback with active VBA error trapping so no runtime error can unwind across `user32`.

#### Scenario: Add-in unload cancels any pending deferred edit timer
- **WHEN** `Auto_Close` runs while `m_DeferredEditTimerId` is non-zero
- **THEN** the add-in invokes `KillWinTimer` for `m_DeferredEditTimerId`, resets `m_DeferredEditTimerId` to `0`, and clears `m_AppEvents`

#### Scenario: Win32 timer callback never re-enables unhandled error propagation
- **WHEN** `DeferredDoubleClickEditTimer` executes after `SetWinTimer` fires
- **THEN** the callback clears the timer and invokes `EditEquationMacro` under an active `On Error GoTo` handler without calling `On Error GoTo 0` inside the `TIMERPROC`

### Requirement: Multiline LaTeX picture toggle
Slide add-ins SHALL use double dollar delimiters when returning multiline equation text and single dollar delimiters for single-line text.

#### Scenario: Repeated toggle
- **WHEN** a multiline matrix toggles from a picture to source and back
- **THEN** the display scanner recognizes the entire returned block and converts it into one picture
