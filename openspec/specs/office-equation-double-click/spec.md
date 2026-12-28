# office-equation-double-click Specification

## Purpose

Defines cross-host double-click-to-edit equation interception across supported Office and WPS add-ins, selection-tab stability in WPS Writer, MathType OLE coexistence priority on Windows, and authenticated host-capability reporting from the local bridge.

## Requirements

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
