# Spec Delta

## ADDED Requirements

### Requirement: Persisted error report directory preference and validation
The desktop application SHALL persist an optional `error_report_dir` path in `settings.json`, save changes immediately and atomically when the user chooses or resets the folder in **About**, and sanitize blank, null-byte-containing, or non-absolute stored paths back to `None` (default `<data_local_dir>/error-reports`) on load without failing startup.

#### Scenario: Custom error report directory persists across restarts
- **WHEN** the user selects a valid absolute directory for error reports in **About** and restarts the desktop application
- **THEN** `settings.json` retains `error_report_dir` and the desktop application restores that custom folder on launch

#### Scenario: Invalid or empty stored error report path falls back to default safely
- **WHEN** `settings.json` contains an empty string, relative path, or null-byte string for `error_report_dir`
- **THEN** sanitization normalizes `error_report_dir` to `None` so Desktop, Bridge, and CLI fall back to `<data_local_dir>/error-reports` without error
