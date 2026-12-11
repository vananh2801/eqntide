## ADDED Requirements

### Requirement: Configurable active-region underline preference in Settings
The Settings view SHALL provide an `Active region underline` control directly after `Startup focus` with `Off` (default) and `On` choices, persisting `caret_underline` atomically in `settings.json` and defaulting omitted values to `false`.

#### Scenario: Toggling active-region underline in Settings persists across restarts
- **WHEN** the user switches `Active region underline` in Settings from `Off` to `On`
- **THEN** the updated `caret_underline: true` value is saved immediately to `settings.json` and restored when reloading the desktop application

#### Scenario: Missing active-region underline field defaults safely to Off
- **WHEN** an existing `settings.json` omits `caret_underline`
- **THEN** the desktop application defaults `caret_underline` to `false` (`Off`) without failing startup
