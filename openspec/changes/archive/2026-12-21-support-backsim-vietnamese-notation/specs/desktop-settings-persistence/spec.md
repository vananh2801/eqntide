# Spec Delta

## MODIFIED Requirements

### Requirement: Configurable symbol notation preference in Settings
The Settings view SHALL provide a `Symbol notation` control with `Textbook` (default) and `AMS` choices, persisting `symbol_notation` (`"textbook"` or `"ams"`) atomically in `settings.<version>.json`, accepting legacy `"vietnamese"` and `"international"` aliases, defaulting omitted or invalid values to `"textbook"`, participating in versioned migration and reconciliation, and exposing read-only preference discovery for `eqntide-bridge`.

#### Scenario: New and existing installations default to International symbol notation
- **WHEN** no settings file exists or an existing `settings.<version>.json` omits `symbol_notation`
- **THEN** `symbol_notation` defaults to `Textbook` (`"textbook"`) while preserving all other valid preferences
- **AND** legacy stored values `"vietnamese"` and `"international"` load as `Textbook` and `AMS` respectively

#### Scenario: Switching Symbol notation in Settings persists immediately and survives restart
- **WHEN** the user selects `AMS` or `Textbook` under `Symbol notation` in **Settings** and restarts the desktop application
- **THEN** the active `settings.<version>.json` contains `"symbol_notation": "ams"` or `"textbook"` written atomically
- **AND** the application restores the selected choice on restart without rewriting an unchanged file while idle

#### Scenario: Invalid symbol_notation resets only its own field
- **WHEN** a settings file contains `"symbol_notation": "unknown"` or a non-string value alongside valid preferences
- **THEN** only `symbol_notation` defaults to `Textbook` while all other valid settings are preserved

#### Scenario: Bridge reads symbol_notation read-only from active versioned settings
- **WHEN** `eqntide-bridge` resolves `symbol_notation` before or after the desktop application launches
- **THEN** it reads `"symbol_notation"` from `settings.<V>.json` (or falls back read-only to the highest SemVer existing settings file, accepting legacy `"vietnamese"`/`"international"` aliases and defaulting to `Textbook` if absent or invalid) without creating or renaming files
