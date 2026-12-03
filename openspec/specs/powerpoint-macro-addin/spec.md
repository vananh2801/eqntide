# powerpoint-macro-addin Specification

## Purpose

Defines the Microsoft PowerPoint global macro-enabled add-in (`EqnTide.ppam`), its Ribbon commands, MathType-compatible picture insertion and disabled native OMML editing, metadata round-tripping, LaTeX toggling, and Windows auto-load installation.

## Requirements

### Requirement: PowerPoint global add-in packages valid PresentationML, Ribbon UI, and VBA modules
The repository SHALL generate `powerpoint-template/EqnTide.ppam` containing valid PresentationML parts, `customUI/customUI14.xml` defining the `EqnTideTab` Ribbon tab, and an MS-OVBA compliant `ppt/vbaProject.bin` whose project name differs from its standard module name to avoid VBE namespace collisions.

#### Scenario: Generated PPAM passes structural and Ribbon callback validation
- **WHEN** `powerpoint-template/build_ppam.py` builds `EqnTide.ppam` from `powerpoint-template/EqnTide.bas`
- **THEN** the archive contains `ppt/presentation.xml`, `ppt/vbaProject.bin`, and `customUI/customUI14.xml`
- **AND** every Ribbon `onAction` callback (`RibbonInsertEquation`, `RibbonEditEquation`, `RibbonToggleLatex`, `RibbonBatchConverter`) resolves to a matching `Public Sub <callback>(control As IRibbonControl)` in the VBA module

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
- **WHEN** `scripts/install-addin.ps1` runs on Windows without `-Uninstall`, and later runs with `-Uninstall`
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
