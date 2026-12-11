# desktop-settings-persistence Specification

## Purpose

Persists user preferences and recent palette history across desktop application restarts on Linux and Windows while keeping Office add-in session parameters isolated from saved defaults.

## Requirements

### Requirement: Cross-platform preferences persistence location
The desktop application SHALL store user preferences in a per-user JSON file inside the operating system's standard application configuration directory on both Linux and Windows.

#### Scenario: Preferences persist across application restarts
- **WHEN** the user modifies preferences and restarts the desktop application
- **THEN** the saved preferences file is loaded from the platform configuration directory and the previous values are restored

### Requirement: Persisted user settings scope and validation
The desktop application SHALL persist and restore editor, appearance, background, palette, shortcut, and batch preferences, safely clamp or default invalid stored values, and ignore legacy canvas preset and palette history keys.

#### Scenario: Persisted preferences retain their complete scope and numeric constraints
- **WHEN** the desktop application saves or restores user preferences, including legacy, missing, invalid, or non-finite values
- **THEN** The desktop application SHALL persist and restore canvas zoom (clamped to `1.5..=4.0` and snapped to `0.01` / `1%` increments), LaTeX source font size (`latex_font_pt`, clamped to `8.0..=32.0`, snapped to `0.5 pt` increments, and defaulting to `13.0` when omitted or non-finite), appearance theme, custom app background settings (`background_mode`, `background_image`, `background_opacity`, `canvas_opacity`, `background_accent_enabled`, `background_accent`), startup focus target, font size, equation output target, active palette category, sidebar label visibility (`sidebar_collapsed`, default `false`), customized palette shortcut overrides (`palette_shortcuts`), batch conversion target, and batch overwrite option, clamping or defaulting invalid stored values safely while ignoring legacy palette history (`recent_palette`) and canvas preset keys (`canvas_light`, `canvas_dark`) in existing JSON files.

#### Scenario: Valid persisted settings restore on launch
- **WHEN** the preferences file contains valid values for zoom, LaTeX source font size, theme, custom app background settings, startup focus target, font size, output target, category, sidebar label visibility, palette shortcut overrides, batch target, and batch overwrite
- **THEN** the desktop application launches with those values applied

#### Scenario: Corrupt or out-of-range preferences fall back without failing
- **WHEN** the preferences file is missing, contains invalid JSON, or contains out-of-range or off-step numbers or unknown identifiers
- **THEN** the application starts normally with safe clamped/snapped or default values (`zoom` snapped to `1%` increments, `font_pt` snapped to `0.5 pt` increments, and `latex_font_pt` clamped to `8.0..=32.0` snapped to `0.5 pt` increments or defaulting to `13.0` when non-finite/omitted) without reporting a startup crash

#### Scenario: Empty Recent category does not trap startup
- **WHEN** the saved category is the removed `Recent` identifier, with any stored history
- **THEN** the application starts on the default populated Fractions category and preserves other valid preferences

#### Scenario: Per-mode canvas color presets persist and sanitize
- **WHEN** an older preferences file contains legacy `canvas_light` or `canvas_dark` keys
- **THEN** the application ignores those legacy keys without failing and uses `Ayu light` in Light mode and `Ayu dark` in Dark mode while preserving all other preferences

#### Scenario: Startup focus target defaults safely when missing or invalid
- **WHEN** the preferences file omits `startup_focus` or stores an unrecognized value
- **THEN** the application safely defaults `startup_focus` to `Equation canvas`

#### Scenario: Background opacity clamps and defaults safely
- **WHEN** `background_opacity` is non-finite or out of range
- **THEN** `background_opacity` clamps safely into the valid range (`0.38..=1.00`, snapped to `0.01` / `1%` increments, defaulting to a readable default when non-finite)

#### Scenario: Canvas opacity defaults to 100% and clamps safely
- **WHEN** `canvas_opacity` is omitted from an existing `settings.json`, non-finite, or out of range
- **THEN** `canvas_opacity` defaults to `1.0` (`100%`) when omitted or non-finite and clamps safely into `0.38..=1.00` (snapped to `0.01` / `1%` increments) when out of range

#### Scenario: Legacy settings without background mode migrate seamlessly
- **WHEN** an existing `settings.json` specifies `background_image` without `background_mode`
- **THEN** the desktop application defaults `background_mode` to `image` when `background_image` is present and `solid` when `background_image` is absent, and defaults `background_accent_enabled` to `true`

#### Scenario: Switching to solid mode preserves saved background image and accent seed
- **WHEN** the user switches `background_mode` from `image` to `solid`
- **THEN** `background_mode` persists as `solid`, `background_image`, `background_accent`, `background_opacity`, and `canvas_opacity` remain saved in `settings.json`, and the managed PNG file remains on disk for instant re-enabling

#### Scenario: Customized and cleared palette shortcuts persist and sanitize safely
- **WHEN** `settings.json` omits `palette_shortcuts`, clears a default shortcut explicitly (for example setting `\frac{#?}{#?}` to `null`), or contains unknown palette sources, invalid chords, system-reserved chords, or duplicate shortcut chords
- **THEN** missing `palette_shortcuts` falls back to the default shortcut set, explicit `null` overrides keep cleared default shortcuts unassigned across restarts, and invalid, system-reserved, or duplicate entries are sanitized safely without crashing

#### Scenario: Saving preferences omits legacy palette history
- **WHEN** the application saves preferences after loading legacy `recent_palette` data
- **THEN** the saved JSON omits `recent_palette` and retains the user's other valid settings

### Requirement: Immediate save on user changes
The desktop application SHALL persist updated preferences atomically whenever the user changes a persisted setting (including zooming via `Ctrl+Wheel` on the Equation Canvas or `LaTeX source` box, selecting, adjusting, or clearing the app background, or modifying, clearing, swapping, or resetting palette shortcuts).

#### Scenario: User setting edits write safely to disk
- **WHEN** the user adjusts footer zoom or font size (via drag, direct text entry, or mouse wheel), zooms the Equation Canvas or `LaTeX source` box via `Ctrl+Wheel`, toggles theme, changes startup focus, modifies app background settings, modifies or resets palette shortcuts, changes output target, switches palette category, toggles sidebar labels, or changes batch options
- **THEN** the updated preferences are written atomically to the preferences file without corrupting existing content on failure (with drag edits flushing on pointer release and discrete wheel or text-commit edits flushing cleanly)

#### Scenario: Palette insertion changes the equation without writing preferences
- **WHEN** the user inserts a palette item by clicking or using its keyboard shortcut with no pending preference edits
- **THEN** the equation updates and the preferences file is unchanged

#### Scenario: Sidebar label visibility persists across restarts
- **WHEN** the user toggles sidebar labels and restarts the desktop application
- **THEN** the selected expanded or compact sidebar mode is restored from the saved preference
- **AND** settings files that omit `sidebar_collapsed` default to expanded labels

### Requirement: Configurable startup focus target in Settings
The Settings view SHALL provide a clear control allowing the user to choose whether opening the window focuses `Equation canvas` (default) or `LaTeX source`.

#### Scenario: Selecting LaTeX source in Settings updates persisted startup focus
- **WHEN** the user switches the `Startup focus` setting in Settings from `Equation canvas` to `LaTeX source`
- **THEN** the preference is saved immediately and used when opening subsequent editor windows or sessions

### Requirement: Office session isolation
Values supplied transiently by an Office add-in session (`font_pt` and `target_mode`) SHALL apply only to that editing session and SHALL NOT overwrite the user's persisted standalone defaults.

#### Scenario: Opening an Office equation leaves saved defaults intact
- **WHEN** an Office session loads an equation with its own `font_pt` or `target_mode` and the user closes without manually changing footer controls
- **THEN** the saved preferences file retains the user's previously saved `font_pt` and `target`

### Requirement: Managed app background image storage and fallback
When the user selects a custom background image, the desktop application SHALL import and store a normalized copy inside the application configuration directory alongside `settings.json` (rather than relying on the original file staying in place), clean up replaced or cleared managed files, and fall back safely to the default Ayu solid background if the managed image file is missing or unreadable at runtime.

#### Scenario: Deleting or moving the original image file does not break the app background
- **WHEN** the user selects an image from an external folder and later moves or deletes that original file before restarting the application
- **THEN** the application restores the custom background from the managed copy inside its configuration directory when `background_mode` is `image`

#### Scenario: Clearing the background removes the managed image reference and file
- **WHEN** the user clicks **Clear** in Settings
- **THEN** the persisted `background_image` and `background_accent` fields are cleared immediately, `background_mode` resets to `solid`, and the managed background image file in the configuration directory is removed if present

#### Scenario: Missing or corrupt managed background file fails gracefully
- **WHEN** `settings.json` references a managed background file that no longer exists or cannot be decoded
- **THEN** the application ignores the missing image, renders the standard Ayu solid theme without crashing, and preserves all other user preferences

### Requirement: Persisted error report directory preference and validation
The desktop application SHALL persist an optional `error_report_dir` path in `settings.json`, save changes immediately and atomically when the user chooses or resets the folder in **About**, and sanitize blank, null-byte-containing, or non-absolute stored paths back to `None` (default `<data_local_dir>/error-reports`) on load without failing startup.

#### Scenario: Custom error report directory persists across restarts
- **WHEN** the user selects a valid absolute directory for error reports in **About** and restarts the desktop application
- **THEN** `settings.json` retains `error_report_dir` and the desktop application restores that custom folder on launch

#### Scenario: Invalid or empty stored error report path falls back to default safely
- **WHEN** `settings.json` contains an empty string, relative path, or null-byte string for `error_report_dir`
- **THEN** sanitization normalizes `error_report_dir` to `None` so Desktop, Bridge, and CLI fall back to `<data_local_dir>/error-reports` without error

### Requirement: Unchanged idle preferences remain untouched
The desktop application SHALL leave the preferences file unchanged when no persisted preference value has changed and no previous preference save remains pending. Idle rendering, caret blinking, focus transitions, and passive hover SHALL NOT create recurring preference writes.

#### Scenario: Idle canvas preserves the preferences file
- **WHEN** the editor remains idle after pending preference saves and startup work finish
- **THEN** caret updates and unchanged UI passes do not rewrite or replace the preferences file

#### Scenario: Hover and focus transitions preserve preferences
- **WHEN** the user hovers over sidebar or palette controls, moves the pointer outside the window, or changes window focus without editing a persisted preference
- **THEN** the preferences file is neither rewritten nor replaced

#### Scenario: Re-selecting an unchanged preference does not save again
- **WHEN** the user selects an already active category or output target with no pending preference changes
- **THEN** the application preserves the preferences file while retaining the expected selection and editor focus behavior

#### Scenario: Actual preference changes still save immediately
- **WHEN** the user selects a different palette category or commits another persisted preference change
- **THEN** the application retains immediate atomic persistence, including existing pointer-release coalescing for drag edits, and performs no recurring saves after the change settles

### Requirement: Configurable active-region underline preference in Settings
The Settings view SHALL provide an `Active region underline` control directly after `Startup focus` with `Off` (default) and `On` choices, persisting `caret_underline` atomically in `settings.json` and defaulting omitted values to `false`.

#### Scenario: Toggling active-region underline in Settings persists across restarts
- **WHEN** the user switches `Active region underline` in Settings from `Off` to `On`
- **THEN** the updated `caret_underline: true` value is saved immediately to `settings.json` and restored when reloading the desktop application

#### Scenario: Missing active-region underline field defaults safely to Off
- **WHEN** an existing `settings.json` omits `caret_underline`
- **THEN** the desktop application defaults `caret_underline` to `false` (`Off`) without failing startup
