# Spec Delta

## ADDED Requirements

### Requirement: Standalone dialogs apply persisted settings sanitization and adaptive accent resolution
When launching standalone `eqntide-desktop --dialog` windows, the desktop application SHALL sanitize loaded `settings.json` values using the same validation rules as the main desktop window and resolve the active accent color consistently with main-window background accent preferences.

#### Scenario: Out-of-range or malformed persisted values are sanitized before rendering standalone dialog
- **WHEN** `settings.json` contains out-of-range opacity, invalid accent strings, or unrecognized enum values and `eqntide-desktop --dialog` opens
- **THEN** the dialog loads sanitized fallback settings matching the main application's validation rules and applies the active accent consistently without panicking
