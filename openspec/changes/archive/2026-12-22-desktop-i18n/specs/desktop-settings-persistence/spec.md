# Spec Delta

## ADDED Requirements

### Requirement: Configurable language preference in Settings
The Settings view SHALL provide a `Language` control directly after `Appearance` with selectable buttons for each registered language defaulting to `English` (`"en"`), persisting `language` atomically in `settings.<version>.json`, defaulting omitted, unknown, or wrong-type stored values to `"en"` independently of other preferences, and participating in versioned settings migration and reconciliation.

#### Scenario: New and existing installations default to English
- **WHEN** no settings file exists or an existing `settings.<version>.json` omits `language`
- **THEN** `language` defaults to `"en"` (`English`) while preserving all other valid preferences

#### Scenario: Switching Language in Settings persists immediately and survives restart
- **WHEN** the user selects `Tiếng Việt` under **Language** in **Settings** and restarts the desktop application
- **THEN** the active `settings.<version>.json` contains `"language": "vi"` written atomically
- **AND** the application launches with Vietnamese active without rewriting an unchanged file while idle

#### Scenario: Invalid or unknown language resets only its own field
- **WHEN** a settings file contains `"language": "xx-invalid"` or a non-string value alongside valid preferences
- **THEN** only `language` defaults to `"en"` while all other valid settings are preserved

#### Scenario: Version migration retains the selected language
- **WHEN** first launch of a new application version migrates valid preferences from an older versioned settings file containing `"language": "vi"`
- **THEN** the new settings file retains `"language": "vi"` while leaving the old file intact
