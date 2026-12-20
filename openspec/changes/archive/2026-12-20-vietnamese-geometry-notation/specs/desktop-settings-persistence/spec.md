# Spec Delta

## ADDED Requirements

### Requirement: Configurable symbol notation preference in Settings
The Settings view SHALL provide a `Symbol notation` control with `International` (default) and `Vietnamese` choices, persisting `symbol_notation` (`"international"` or `"vietnamese"`) atomically in the active `settings.<version>.json` file, defaulting omitted, unknown, or wrong-type stored values independently to `"international"`, participating in versioned migration and same-version schema reconciliation, and exposing read-only preference discovery for `eqntide-bridge`.

#### Scenario: New and existing installations default to International symbol notation
- **WHEN** no settings file exists or an existing `settings.<version>.json` omits `symbol_notation`
- **THEN** `symbol_notation` defaults to `International` (`"international"`) while preserving all other valid preferences

#### Scenario: Switching Symbol notation in Settings persists immediately and survives restart
- **WHEN** the user selects `Vietnamese` under `Symbol notation` in **Settings** and restarts the desktop application
- **THEN** the active `settings.<version>.json` contains `"symbol_notation": "vietnamese"` written atomically
- **AND** the application restores `Vietnamese` on restart without rewriting an unchanged file while idle

#### Scenario: Invalid symbol_notation resets only its own field
- **WHEN** a settings file contains `"symbol_notation": "unknown"` or a non-string value alongside valid preferences
- **THEN** only `symbol_notation` defaults to `International` while all other valid settings are preserved

#### Scenario: Bridge reads symbol_notation read-only from active versioned settings
- **WHEN** `eqntide-bridge` resolves `symbol_notation` before or after the desktop application launches
- **THEN** it reads `"symbol_notation"` from `settings.<V>.json` (or falls back read-only to the highest SemVer existing settings file, defaulting to `International` if absent or invalid) without creating or renaming files
