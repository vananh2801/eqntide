# desktop-issue-reporting Specification

## Purpose

Provides controls in the EqnTide Desktop About tab to inspect, change, open, and reset the error report folder and to launch a pre-filled GitHub issue report in the system browser.

## Requirements

### Requirement: About tab provides error report folder management controls
The Desktop **About** tab SHALL display the currently resolved error report folder path (indicating when the default `<data_local_dir>/error-reports` path is active) and SHALL provide **Choose folder…**, **Open folder**, and **Reset default** actions.

#### Scenario: Choosing a custom error report folder updates display and persists immediately
- **WHEN** the user clicks **Choose folder…** in the **About** tab and selects a directory
- **THEN** the **About** tab displays the selected directory immediately and persists `error_report_dir` atomically to `settings.json`

#### Scenario: Opening the error report folder creates the default folder if missing
- **WHEN** the user clicks **Open folder** in the **About** tab
- **THEN** the desktop application ensures the active error report directory exists and opens it in the platform file manager

#### Scenario: Resetting returns to the default error-reports path
- **WHEN** the user has a custom `error_report_dir` configured and clicks **Reset default**
- **THEN** `error_report_dir` is cleared in `settings.json` and the **About** tab displays the default `<data_local_dir>/error-reports` directory

### Requirement: About tab provides a validated GitHub issue reporting button
The Desktop **About** tab SHALL provide a **Report an Issue on GitHub** button that opens a validated `https://github.com/vananh2801/eqntide/issues/new` URL in the system browser, pre-filling EqnTide version, operating system/architecture, and brief instructions to attach the exported error report bundle without sending background telemetry or requiring GitHub credentials.

#### Scenario: Clicking Report an Issue on GitHub opens a pre-filled browser URL
- **WHEN** the user clicks **Report an Issue on GitHub** in the **About** tab
- **THEN** the desktop application dispatches a validated `https://github.com/vananh2801/eqntide/issues/new?...` URL to the active system browser handler containing URL-encoded version and OS/architecture metadata and guidance to attach the error report bundle

#### Scenario: GitHub issue reporting never sends automatic background requests
- **WHEN** an error occurs or the user opens the **About** tab without clicking **Report an Issue on GitHub**
- **THEN** the desktop application MUST NOT initiate any outbound network request or automatically open the browser
