# desktop-window-activation Specification

## Purpose
Give EqnTide keyboard focus when Windows users open it from a WPS add-in or the installer.

## Requirements

### Requirement: WPS opens a keyboard-ready editor
Insert and Edit in Windows WPS Writer and Presentation SHALL open the requested equation session in the foreground with its input ready for typing.

#### Scenario: Cold start
- **WHEN** the user invokes either command while the desktop application is closed
- **THEN** EqnTide appears above WPS and the first character typed when the editor is ready edits the equation without a click

#### Scenario: Existing window
- **WHEN** the user invokes either command with an idle EqnTide window behind WPS
- **THEN** that window comes forward and accepts equation input without a click

### Requirement: Installer launch activates the desktop
The Windows installer SHALL open a keyboard-ready foreground EqnTide window when the user selects the launch option.

#### Scenario: Finish setup from Explorer
- **WHEN** the user finishes installation with Launch EqnTide selected
- **THEN** the visible EqnTide window receives keyboard input without selecting it in the taskbar
