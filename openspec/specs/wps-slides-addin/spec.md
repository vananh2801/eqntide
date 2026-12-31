# wps-slides-addin Specification

## Purpose

Defines the WPS Office Presentation (`wpp`) JavaScript add-in (`addins/wps-slides/`), its Ribbon UI, MathType picture equation workflows and the native OMML restriction, bridge authentication and cold-start integration, and Linux/Windows `jsaddons` registration alongside WPS Writer.

## Requirements

### Requirement: WPS Presentation add-in provides Ribbon UI and authenticates with the local bridge
The WPS Slides add-in (`addins/wps-slides/`) SHALL define a custom `TabEqnTide` Ribbon tab with `Insert Equation`, `Edit Equation`, `Toggle LaTeX`, and `Batch Converter` controls, cold-start `eqntide://open` when the bridge is offline, receive synced per-user `bridge-token.js` in `EqnTideSlides` / `EqnTideSlides_1.0.0`, and send `X-EqnTide-Token` on all non-health bridge requests.

#### Scenario: WPS Slides add-in dispatches Ribbon actions and includes bridge auth token
- **WHEN** WPS Presentation loads `addins/wps-slides/index.html` and the user activates a Ribbon button
- **THEN** `OnAction` dispatches asynchronously without blocking the Ribbon thread
- **AND** requests to `/session/*`, `/target`, `/convert/snippet`, and `/window/show` include the `X-EqnTide-Token` header while `/health` omits it

### Requirement: WPS Presentation uses MathType picture output and disables native OMML
The add-in SHALL insert MathType-compatible EMF pictures with PNG fallback and round-trip metadata. It SHALL identify its sessions with source_app "wps_slides", request MathType output, reject OMML save results, and decline editing native OMML equations before opening a session. The implementation SHALL preserve the original slide and its links.

#### Scenario: Inserting a picture falls back from EMF to PNG
- **WHEN** WPS rejects an EMF result and the bridge provides PNG
- **THEN** the add-in inserts the PNG picture with equation metadata on the original slide

#### Scenario: OMML is selected as the shared desktop default
- **WHEN** the user opens Insert Equation or edits a picture or LaTeX in WPS Slides
- **THEN** the session uses MathType and the desktop disables the OMML button
- **AND** hovering the disabled button shows "OMML insertion is not supported in WPS Slides."
- **AND** the restriction applies only while a WPS Slides session is active and does not overwrite the saved target preference

#### Scenario: An OMML result reaches the add-in or bridge
- **WHEN** a WPS Slides session submits or receives OMML output
- **THEN** the bridge rejects an OMML update with HTTP 422 and the add-in refuses OMML insertion
- **AND** the original slide, textbox, clipboard, and slide count are preserved

#### Scenario: Editing a native OMML equation
- **WHEN** the user invokes Edit Equation on a native OMML textbox
- **THEN** the add-in reports that native OMML editing is unsupported and opens no session
- **AND** native OMML API experiments and PPTX slide replacement are not invoked

### Requirement: WPS Presentation edits pictures and converts delimited LaTeX
The add-in SHALL open tagged picture equations and delimited LaTeX for editing. Toggle LaTeX SHALL convert LaTeX into pictures and tagged equations into LaTeX, honoring escaped dollar signs and isolating HTTP 422 failures.

#### Scenario: Batch Toggle LaTeX over mixed valid and invalid formulas isolates 422 errors
- **WHEN** a user selects text or text shapes containing both valid LaTeX formulas and an invalid formula rejected with HTTP `422`
- **THEN** valid formulas convert to MathType picture shapes, invalid formulas remain intact in text, and the summary reports found, converted, and skipped/error counts

### Requirement: Setup scripts and installers register both WPS Writer and WPS Presentation add-ins
`scripts/install/configure_wps.py`, `scripts/install/install-addin.sh`, `scripts/install/install-addin.ps1`, `scripts/install/install-session-addins.py`, `scripts/packaging/package_native.py`, and `scripts/packaging/installer.nsi` SHALL install, stage, and uninstall `EqnTideSlides` (`type="wpp"`) alongside `EqnTide` (`type="wps"`) without overwriting third-party `jsaddons` entries.

#### Scenario: Installing and uninstalling WPS add-ins preserves third-party wps and wpp entries
- **WHEN** `configure_wps.py` installs EqnTide into a `jsaddons` directory containing existing third-party `wps` and `wpp` add-ins and later runs `--uninstall`
- **THEN** `publish.xml` and `authaddin.json` contain both `EqnTide` (`type="wps"`) and `EqnTideSlides` (`type="wpp"`) after install
- **AND** `--uninstall` removes only EqnTide entries while keeping third-party `wps` and `wpp` entries intact

### Requirement: Selecting an equation in WPS Presentation preserves the active Ribbon tab
The WPS Slides add-in (`addins/wps-slides/`) SHALL NOT call `ribbon.ActivateTab("TabEqnTide")` on selection changes or load, while keeping `WindowSelectionChange` action-ownership validation active. Because WPP's JavaScript API (`libjswppapi`) does not expose `WindowBeforeDoubleClick`, the add-in SHALL NOT emulate double-click via `WindowSelectionChange`.

#### Scenario: Selecting an equation shape leaves the active Ribbon tab unchanged
- **WHEN** the user selects an EqnTide equation picture or MathType OLE shape in WPS Presentation on Linux or Windows
- **THEN** the add-in does not invoke `ribbon.ActivateTab("TabEqnTide")`
- **AND** active action ownership validation still runs on selection changes

#### Scenario: Repeated selection events do not trigger Edit Equation
- **WHEN** the user clicks or re-selects an EqnTide equation shape in WPS Presentation
- **THEN** `WindowSelectionChange` does not launch `EditEquation` automatically

### Requirement: WPS Slides Toggle LaTeX safely skips native OMML in mixed selections
When a user invokes Toggle LaTeX in WPS Presentation on a selection containing unsupported native OMML equations alongside EqnTide picture equations or delimited LaTeX, the add-in SHALL leave native OMML equations untouched without error and without invoking unstable native OMML host APIs, while converting all supported MathType pictures and delimited LaTeX.

#### Scenario: Mixed selection of EqnTide pictures and native OMML converts all supported pictures
- **WHEN** a user selects both EqnTide MathType picture shapes and native OMML textboxes (or delimited LaTeX shapes) in WPS Presentation and invokes Toggle LaTeX
- **THEN** all supported EqnTide picture shapes and delimited LaTeX formulas convert cleanly
- **AND** unsupported native OMML shapes remain intact without causing script errors or reporting client errors

#### Scenario: Selection containing only unsupported native OMML leaves the slide unchanged
- **WHEN** a user selects only native OMML shapes without supported EqnTide pictures or delimited LaTeX in WPS Presentation and invokes Toggle LaTeX
- **THEN** the slide remains unchanged and the add-in presents a non-error informational notice without crashing or invoking native OMML APIs

### Requirement: Multiline LaTeX picture toggle
Slide add-ins SHALL use double dollar delimiters when returning multiline equation text and single dollar delimiters for single-line text.

#### Scenario: Repeated toggle
- **WHEN** a multiline matrix toggles from a picture to source and back
- **THEN** the display scanner recognizes the entire returned block and converts it into one picture
