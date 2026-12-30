# desktop-settings-persistence Specification

## Purpose

Persists user preferences and recent palette history across desktop application restarts on Linux and Windows while keeping Office add-in session parameters isolated from saved defaults.

## Requirements

### Requirement: Cross-platform preferences persistence location
The desktop application SHALL store user preferences in a per-user versioned JSON file named `settings.<version>.json` (using the full release version including any pre-release suffix, such as `settings.1.10.0.json` or `settings.1.10.0-beta.1.json`) inside the operating system's standard application configuration directory on both Linux and Windows, while keeping prior versioned settings files on disk.

#### Scenario: Preferences persist across application restarts
- **WHEN** the user modifies preferences and restarts the same desktop application version `<V>`
- **THEN** `settings.<V>.json` is loaded from the platform configuration directory and the previous values are restored

#### Scenario: Bridge and CLI read active versioned settings with read-only fallback
- **WHEN** `eqntide-bridge` or `eqntide-cli` reads shared preferences (`target` or `error_report_dir`) before the desktop application has launched for version `<V>`
- **THEN** it reads `settings.<V>.json` when present and otherwise falls back read-only to the highest SemVer existing `settings.<ver>.json` file (or legacy `settings.json` treated as `1.9.0`) without creating or renaming files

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
When the user selects a custom background image, the desktop application SHALL import and store a normalized copy inside the application configuration directory alongside the versioned settings files (rather than relying on the original file staying in place), clean up replaced or cleared managed files, and fall back safely to the default Ayu solid background if the managed image file is missing or unreadable at runtime.

#### Scenario: Deleting or moving the original image file does not break the app background
- **WHEN** the user selects an image from an external folder and later moves or deletes that original file before restarting the application
- **THEN** the application restores the custom background from the managed copy inside its configuration directory when `background_mode` is `image`

#### Scenario: Clearing the background removes the managed image reference and file
- **WHEN** the user clicks **Clear** in Settings
- **THEN** the persisted `background_image` and `background_accent` fields are cleared immediately, `background_mode` resets to `solid`, and the managed background image file in the configuration directory is removed if present

#### Scenario: Missing or corrupt managed background file fails gracefully
- **WHEN** the active versioned settings file references a managed background file that no longer exists or cannot be decoded
- **THEN** the application ignores the missing image, renders the standard Ayu solid theme without crashing, and preserves all other user preferences

### Requirement: Persisted error report directory preference and validation
The desktop application SHALL persist an optional `error_report_dir` path in the active `settings.<version>.json` file, save changes immediately and atomically when the user chooses or resets the folder in **About**, and sanitize blank, wrong-type, null-byte-containing, or non-absolute stored paths back to `None` (default `<data_local_dir>/error-reports`) on load without failing startup.

#### Scenario: Custom error report directory persists across restarts
- **WHEN** the user selects a valid absolute directory for error reports in **About** and restarts the desktop application
- **THEN** the active `settings.<version>.json` retains `error_report_dir` and the desktop application restores that custom folder on launch

#### Scenario: Invalid or empty stored error report path falls back to default safely
- **WHEN** the settings file contains an empty string, non-string value, relative path, or null-byte string for `error_report_dir`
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
The Settings view SHALL provide an `Active region underline` control directly after `Startup focus` with `Off` (default) and `On` choices, persisting `caret_underline` atomically in the active `settings.<version>.json` file and defaulting omitted or wrong-type values to `false`.

#### Scenario: Toggling active-region underline in Settings persists across restarts
- **WHEN** the user switches `Active region underline` in Settings from `Off` to `On`
- **THEN** the updated `caret_underline: true` value is saved immediately to the active `settings.<version>.json` and restored when reloading the desktop application

#### Scenario: Missing active-region underline field defaults safely to Off
- **WHEN** an existing settings file omits `caret_underline`
- **THEN** the desktop application defaults `caret_underline` to `false` (`Off`) without failing startup

### Requirement: First-launch versioned settings migration and legacy rename
On the first desktop launch of version `<V>` when `settings.<V>.json` does not exist, the desktop application SHALL rename any legacy `settings.json` to `settings.1.9.0.json` (if not already present), pick the newest valid `settings.<ver>.json` by SemVer 2.0.0 ordering, merge only intersecting keys with per-field validation, and atomically write `settings.<V>.json` while keeping prior version files intact.

#### Scenario: First launch upgrades legacy settings.json into versioned file
- **WHEN** the configuration directory contains legacy `settings.json` with valid preferences and `settings.<V>.json` does not exist
- **THEN** the desktop application renames `settings.json` to `settings.1.9.0.json`, merges valid intersecting keys into `settings.<V>.json` written atomically, and preserves `settings.1.9.0.json` intact

#### Scenario: Pre-release settings migrate cleanly to newer pre-release and stable releases
- **WHEN** the configuration directory contains `settings.1.9.0.json` and `settings.1.10.0-beta.2.json` and desktop version `1.10.0` launches for the first time
- **THEN** SemVer 2.0.0 ordering selects `settings.1.10.0-beta.2.json` as the newest source file, merges valid intersecting preferences into `settings.1.10.0.json`, drops beta-only removed keys, and keeps prior files untouched

#### Scenario: Multi-digit SemVer minor versions sort numerically rather than lexically
- **WHEN** the configuration directory contains both `settings.1.9.0.json` and `settings.1.10.0.json` and desktop version `1.11.0` launches for the first time
- **THEN** the desktop application selects `settings.1.10.0.json` (not `settings.1.9.0.json`) as the migration source

#### Scenario: Corrupt newest source file falls back to the next newest valid version file
- **WHEN** the newest existing `settings.<ver>.json` file contains invalid JSON and an older valid `settings.<older>.json` exists
- **THEN** the desktop application skips the corrupt file and merges from the next newest valid versioned settings file into `settings.<V>.json`

#### Scenario: Fresh install initializes versioned settings with defaults
- **WHEN** the configuration directory contains no existing settings files and desktop version `<V>` launches for the first time
- **THEN** the desktop application creates `settings.<V>.json` atomically with the default preferences for `<V>`

#### Scenario: Rolling back to a previously run version reuses its existing settings file
- **WHEN** the configuration directory already contains `settings.1.10.0.json` and `settings.1.11.0.json` and desktop version `1.10.0` launches
- **THEN** the desktop application loads `settings.1.10.0.json` directly without overwriting `settings.1.11.0.json`

### Requirement: Per-field fault-tolerant deserialization and validation
The desktop application SHALL deserialize and validate persisted preferences field-by-field from a JSON object so that a single field with a wrong JSON type, removed enum choice, or invalid identifier resets only that field to its default while preserving all other valid settings.

#### Scenario: Single invalid enum or wrong-type field does not reset other settings
- **WHEN** a settings file contains `"theme": "removed-theme"` and `"batch_target": "invalid"` alongside valid `"zoom": 2.75`, `"font_pt": 16.0`, and `"caret_underline": true`
- **THEN** the desktop application resets `theme` to `system` and `batch_target` to `0` while preserving `zoom = 2.75`, `font_pt = 16.0`, and `caret_underline = true`

### Requirement: Same-version schema and value drift reconciliation
When `settings.<V>.json` already exists for the running version `<V>`, the desktop application SHALL compare the parsed JSON object against the merged and validated JSON representation and atomically rewrite `settings.<V>.json` once on startup only when keys were added, removed, or normalized, performing zero disk writes when the file already matches.

#### Scenario: Adding or removing a setting without bumping version reconciles on startup
- **WHEN** `settings.<V>.json` already exists on disk but omits a newly added setting key or contains a removed setting key or invalid value
- **THEN** the desktop application merges valid fields, inserts defaults for new keys, drops removed keys, and atomically rewrites `settings.<V>.json` once on startup so subsequent launches perform zero disk writes

#### Scenario: Matching same-version settings file is not rewritten on startup
- **WHEN** `settings.<V>.json` already exists on disk and matches the current schema and validated values
- **THEN** the desktop application loads the file without rewriting or replacing it on disk

### Requirement: Configurable icon style preference in Settings
The Settings view SHALL provide an `Icon style` control directly after `Appearance` with `Math` (default) and `Outline` choices, persisting `icon_style` atomically in `settings.<version>.json`, applying changes immediately to sidebar category buttons, palette tiles, and Keyboard Shortcuts previews, and defaulting omitted, unknown, or wrong-type stored values to `math`.

#### Scenario: Selecting Outline or Math in Settings updates icons immediately and persists
- **WHEN** the user switches `Icon style` in **Settings** between `Math` and `Outline`
- **THEN** `icon_style` is persisted atomically (`"math"` or `"outline"`) and the sidebar category icons, palette tile artwork, and Keyboard Shortcuts icon previews immediately update without restarting

#### Scenario: Missing or invalid icon_style defaults safely to Math
- **WHEN** an existing settings file omits `icon_style` or stores an unknown string or non-string value alongside valid settings
- **THEN** the desktop application defaults `icon_style` to `Math` while preserving all other valid settings

### Requirement: Persisted prerelease update preference
The desktop application SHALL persist `include_prerelease_updates` as a boolean in the active `settings.<version>.json`, defaulting missing or wrong-type values to `false` independently of other preferences. Changing the About checkbox SHALL save the value immediately and atomically and restore it on subsequent launches using the existing versioned migration and reconciliation behavior.

#### Scenario: New and existing installations default to stable updates
- **WHEN** no settings file exists or the stored settings omit `include_prerelease_updates`
- **THEN** the checkbox defaults to unchecked and update checks consider only stable releases
- **AND** other valid preferences are retained

#### Scenario: Opt-in survives restart
- **WHEN** the user enables the checkbox and restarts the same application version
- **THEN** the active settings file contains `include_prerelease_updates: true` and the checkbox is checked
- **AND** startup does not trigger an update check

#### Scenario: Opt-out survives restart
- **WHEN** the user disables a previously enabled checkbox and restarts
- **THEN** the active settings file contains `include_prerelease_updates: false` and the checkbox is unchecked

#### Scenario: Invalid preference resets only its own field
- **WHEN** `include_prerelease_updates` is a string, number, null, array, or object alongside other valid preferences
- **THEN** only the prerelease preference defaults to false while those other values are preserved

#### Scenario: Version migration retains the selected update policy
- **WHEN** first launch of a new application version migrates valid preferences from an older versioned settings file containing this boolean
- **THEN** the new settings file retains that value while leaving the old file intact

#### Scenario: Same-version schema reconciliation remains idle after normalization
- **WHEN** a same-version settings file first gains the missing preference with its false default
- **THEN** it is reconciled once according to existing persistence rules
- **AND** subsequent idle rendering and launches do not rewrite an unchanged preferences file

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

### Requirement: Persisted standalone save format preference
The desktop application SHALL persist the selected standalone save format (`save_format` with valid values `png`, `emf`, and `mathml`, defaulting to `png`) across restarts and fall back safely to `png` when omitted, wrong-type, or unrecognized.

#### Scenario: Selected standalone save format persists across restarts
- **WHEN** the user selects `EMF` or `MathML` in the standalone Save format dropdown and restarts the desktop application
- **THEN** `save_format` is saved to the active versioned settings file and the standalone split Save button restores `"Save EMF"` or `"Save MathML"` on launch

#### Scenario: Missing or invalid standalone save format defaults to PNG
- **WHEN** an existing or migrated settings file omits `save_format` or contains an invalid or wrong-type value
- **THEN** the application defaults `save_format` to `png` (`"Save PNG"`) without failing or resetting other valid preferences

### Requirement: Persisted TikZ column split ratio preference
The desktop application SHALL persist `tikz_split_ratio` in `settings.<version>.json` (`0.2..=0.8`, default `0.5`, snapped to `0.01`), participating in per-field fault-tolerant deserialization, SemVer migration, same-version reconciliation, and idle zero-write behavior. Dragging **Column scale** SHALL defer disk persistence until pointer release (zero writes while dragging or if unchanged), while discrete wheel, arrow, and direct-entry edits SHALL persist without blocking the UI thread.

#### Scenario: Default and valid persisted TikZ split ratio restore on launch
- **WHEN** no settings file exists, an existing settings file omits `tikz_split_ratio`, or a settings file stores a valid `tikz_split_ratio` such as `0.35`
- **THEN** omitted values default to `0.5` (`50/50`) and valid stored values restore the corresponding column split ratio on subsequent launches

#### Scenario: Out-of-range or invalid TikZ split ratio sanitizes independently
- **WHEN** a settings file contains `"tikz_split_ratio": 0.95`, `"tikz_split_ratio": 0.05`, or a wrong-type/non-finite value such as `"wide"` alongside other valid preferences
- **THEN** finite out-of-range numbers clamp into `0.2..=0.8` (snapped to `0.01`), wrong-type or non-finite values default to `0.5`, and all other valid preferences are preserved

#### Scenario: Versioned migration and same-version reconciliation preserve TikZ split ratio
- **WHEN** a newer application version migrates from an older `settings.<ver>.json` containing `tikz_split_ratio`, or an existing same-version file first gains the missing key
- **THEN** migration carries the validated value forward while leaving prior files untouched, same-version reconciliation writes the default `0.5` once on startup, and subsequent idle launches perform zero disk writes

#### Scenario: Dragging Column scale coalesces persistence to pointer release
- **WHEN** the user drags **Column scale** across multiple increments and releases the pointer
- **THEN** zero preference writes occur during the active drag, one atomic save occurs on release when the final ratio differs from the prior value, and zero writes occur if the user cancels or returns to the starting ratio
