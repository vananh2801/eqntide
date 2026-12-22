# Spec Delta

## MODIFIED Requirements

### Requirement: Persisted user settings scope and validation
The desktop application SHALL persist and restore editor, appearance, icon style, background, palette, shortcut, standalone export format, and batch preferences, safely clamp finite out-of-range numbers or default invalid/unknown discrete choices and wrong-type fields independently per field, and drop unknown or legacy keys such as canvas preset and palette history keys.

#### Scenario: Persisted preferences retain their complete scope and numeric constraints
- **WHEN** the desktop application saves, migrates, or restores user preferences, including legacy, missing, invalid, wrong-type, or non-finite values
- **THEN** the desktop application SHALL persist and restore canvas zoom (clamped to `1.5..=4.0` and snapped to `0.01` / `1%` increments), LaTeX source font size (`latex_font_pt`, clamped to `8.0..=32.0`, snapped to `0.5 pt` increments, and defaulting to `13.0` when omitted, wrong-type, or non-finite), appearance theme, icon style (`icon_style`, defaulting to `math` when omitted, wrong-type, or unknown), custom app background settings (`background_mode`, `background_image`, `background_opacity`, `canvas_opacity`, `background_accent_enabled`, `background_accent`), startup focus target, active region underline (`caret_underline`), font size, batch font size (`batch_font_pt`), equation output target, standalone save format (`save_format`, defaulting to `png` when omitted, wrong-type, or unknown), active palette category, sidebar label visibility (`sidebar_collapsed`, default `false`), customized palette shortcut overrides (`palette_shortcuts`), batch conversion target, batch overwrite option, and error report directory (`error_report_dir`), clamping finite numeric values or defaulting invalid/out-of-choice fields independently per field while dropping unknown or legacy keys (`recent_palette`, `canvas_light`, `canvas_dark`)

#### Scenario: Valid persisted settings restore on launch
- **WHEN** the preferences file contains valid values for zoom, LaTeX source font size, theme, icon style, custom app background settings, startup focus target, active region underline, font size, batch font size, output target, standalone save format, category, sidebar label visibility, palette shortcut overrides, batch target, batch overwrite, and error report directory
- **THEN** the desktop application launches with those values applied

#### Scenario: Corrupt or out-of-range preferences fall back without failing
- **WHEN** the preferences file is missing, contains invalid JSON, or contains out-of-range or off-step numbers, wrong-type values, or unknown identifiers
- **THEN** the application starts normally with safe clamped/snapped or default values (`zoom` snapped to `1%` increments, `font_pt` snapped to `0.5 pt` increments, and `latex_font_pt` clamped to `8.0..=32.0` snapped to `0.5 pt` increments or defaulting to `13.0` when non-finite/omitted/wrong-type) without reporting a startup crash

#### Scenario: Empty Recent category does not trap startup
- **WHEN** the saved category is the removed `Recent` identifier, with any stored history
- **THEN** the application starts on the default populated Fractions category and preserves other valid preferences

#### Scenario: Per-mode canvas color presets persist and sanitize
- **WHEN** an older preferences file contains legacy `canvas_light` or `canvas_dark` keys
- **THEN** the application drops those legacy keys without failing and uses `Ayu light` in Light mode and `Ayu dark` in Dark mode while preserving all other preferences

#### Scenario: Startup focus target defaults safely when missing or invalid
- **WHEN** the preferences file omits `startup_focus` or stores an unrecognized value
- **THEN** the application safely defaults `startup_focus` to `Equation canvas`

#### Scenario: Background opacity clamps and defaults safely
- **WHEN** `background_opacity` is non-finite, wrong-type, or out of range
- **THEN** finite out-of-range `background_opacity` clamps safely into the valid range (`0.38..=1.00`, snapped to `0.01` / `1%` increments) and non-finite or wrong-type values default to a readable default

#### Scenario: Canvas opacity defaults to 100% and clamps safely
- **WHEN** `canvas_opacity` is omitted from an existing settings file, non-finite, wrong-type, or out of range
- **THEN** `canvas_opacity` defaults to `1.0` (`100%`) when omitted, non-finite, or wrong-type and clamps safely into `0.38..=1.00` (snapped to `0.01` / `1%` increments) when finite and out of range

#### Scenario: Legacy settings without background mode migrate seamlessly
- **WHEN** an existing settings file specifies a valid `background_image` without `background_mode`
- **THEN** the desktop application defaults `background_mode` to `image` when `background_image` is present and `solid` when `background_image` is absent, and defaults `background_accent_enabled` to `true`

#### Scenario: Switching to solid mode preserves saved background image and accent seed
- **WHEN** the user switches `background_mode` from `image` to `solid`
- **THEN** `background_mode` persists as `solid`, `background_image`, `background_accent`, `background_opacity`, and `canvas_opacity` remain saved in the active versioned settings file, and the managed PNG file remains on disk for instant re-enabling

#### Scenario: Customized and cleared palette shortcuts persist and sanitize safely
- **WHEN** a settings file omits `palette_shortcuts`, clears a default shortcut explicitly (for example setting `\frac{#?}{#?}` to `null`), or contains unknown palette sources, invalid chords, system-reserved chords, wrong-type entries, or duplicate shortcut chords
- **THEN** missing `palette_shortcuts` falls back to the default shortcut set, explicit `null` overrides keep cleared default shortcuts unassigned across restarts, and invalid, wrong-type, system-reserved, or duplicate entries are sanitized per entry without resetting valid shortcuts or crashing

#### Scenario: Saving preferences omits legacy palette history
- **WHEN** the application saves or migrates preferences after loading legacy `recent_palette` data
- **THEN** the saved JSON omits `recent_palette` and retains the user's other valid settings

### Requirement: Immediate save on user changes
The desktop application SHALL persist updated preferences atomically whenever the user changes a persisted setting (including zooming via `Ctrl+Wheel` on the Equation canvas or `LaTeX source` box, selecting, adjusting, or clearing the app background, switching the standalone save format, or modifying, clearing, swapping, or resetting palette shortcuts).

#### Scenario: User setting edits write safely to disk
- **WHEN** the user adjusts footer zoom or font size (via drag, direct text entry, or mouse wheel), zooms the Equation canvas or `LaTeX source` box via `Ctrl+Wheel`, toggles theme, changes startup focus, modifies app background settings, modifies or resets palette shortcuts, changes output target, switches standalone save format, switches palette category, toggles sidebar labels, or changes batch options
- **THEN** the updated preferences are written atomically to the preferences file without corrupting existing content on failure (with drag edits flushing on pointer release and discrete wheel or text-commit edits flushing cleanly)

#### Scenario: Palette insertion changes the equation without writing preferences
- **WHEN** the user inserts a palette item by clicking or using its keyboard shortcut with no pending preference edits
- **THEN** the equation updates and the preferences file is unchanged

#### Scenario: Sidebar label visibility persists across restarts
- **WHEN** the user toggles sidebar labels and restarts the desktop application
- **THEN** the selected expanded or compact sidebar mode is restored from the saved preference
- **AND** settings files that omit `sidebar_collapsed` default to expanded labels

## ADDED Requirements

### Requirement: Persisted standalone save format preference
The desktop application SHALL persist the selected standalone save format (`save_format` with valid values `png`, `emf`, and `mathml`, defaulting to `png`) across restarts and fall back safely to `png` when omitted, wrong-type, or unrecognized.

#### Scenario: Selected standalone save format persists across restarts
- **WHEN** the user selects `EMF` or `MathML` in the standalone Save format dropdown and restarts the desktop application
- **THEN** `save_format` is saved to the active versioned settings file and the standalone split Save button restores `"Save EMF"` or `"Save MathML"` on launch

#### Scenario: Missing or invalid standalone save format defaults to PNG
- **WHEN** an existing or migrated settings file omits `save_format` or contains an invalid or wrong-type value
- **THEN** the application defaults `save_format` to `png` (`"Save PNG"`) without failing or resetting other valid preferences
