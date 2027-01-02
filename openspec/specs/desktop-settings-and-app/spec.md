# desktop-settings-and-app Specification

## Purpose

Defines desktop settings persistence, tooltips, custom shortcuts, update checking, and issue reporting.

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

### Requirement: Hover tooltips on every Settings option control
The desktop Settings view SHALL attach a concise, descriptive hover tooltip to every interactive option control inside every Settings card—including option buttons, action buttons, checkboxes, opacity level controls, dropdown filters, search inputs, and shortcut buttons—across both enabled and disabled states.

#### Scenario: Hovering option buttons displays a descriptive tooltip
- **WHEN** the user hovers the pointer over an option button in **Settings** (`Light`, `Dark`, `Math`, `Outline`, `Solid`, `Image`, `Textbook`, `AMS`, `Equation canvas`, `LaTeX source`, `Off`, `On`, or any Language option when present)
- **THEN** a hover tooltip appears explaining the effect of that specific option

#### Scenario: Hovering App background image controls displays descriptive tooltips even when disabled
- **WHEN** the user hovers over `Choose image…`, `Clear`, `Match accent color to background`, `Overlay opacity`, or `Canvas opacity` under **App background** in either enabled or disabled state
- **THEN** a hover tooltip appears explaining that control's purpose (and interaction hint for opacity controls)

#### Scenario: Hovering Keyboard Shortcuts controls displays descriptive tooltips
- **WHEN** the user hovers over `Reset to defaults` (enabled or disabled), the category filter dropdown, the shortcut search field, a palette shortcut button, or a shortcut clear (`×`) button in **Keyboard Shortcuts**
- **THEN** a hover tooltip appears explaining that control's action

### Requirement: Settings card headings remain tooltip-free
The desktop Settings view SHALL NOT attach hover tooltips to section card headings (`Appearance`, `Language`, `Icon style`, `App background`, `Symbol notation`, `Startup focus`, `Active region underline`, and `Keyboard Shortcuts`).

#### Scenario: Hovering a Settings card heading shows no tooltip
- **WHEN** the user hovers the pointer over a Settings card heading label without hovering any interactive option control below it
- **THEN** no tooltip is displayed

### Requirement: Tooltips preserve idle rendering and persistence invariants
Hovering Settings option controls to view tooltips SHALL NOT mark settings dirty, trigger preference file writes, or leave continuous repaints running after the pointer moves away.

#### Scenario: Passive hover over Settings options does not write settings
- **WHEN** the user hovers across Settings option controls without clicking or changing any value
- **THEN** `settings.<version>.json` is not written and `settings_dirty` remains false

### Requirement: Two-column keyboard shortcuts panel directly in Settings
The desktop **Settings** tab SHALL render a full-width **Keyboard Shortcuts** card with a single-row header (**Keyboard Shortcuts**, **Reset to defaults**, search box, and category dropdown) above two borderless `30%` / `70%` `panel_bg` columns separating read-only system shortcuts on the left from customizable palette shortcuts on the right.

#### Scenario: Header places Reset to defaults to the left of search and category filters
- **WHEN** the user opens the **Settings** tab and views the **Keyboard Shortcuts** card
- **THEN** `"Keyboard Shortcuts"` sits on the left of the header row while `"Reset to defaults"`, `"Search label, LaTeX, or shortcut…"`, and `"All categories"` sit right-aligned on the same header row in left-to-right order (`title < Reset < Search < Category`), and separate muted section subheadings are omitted

#### Scenario: Left column displays split read-only system shortcuts and preserves outer page scrolling
- **WHEN** the user views the left `30%` column of the **Keyboard Shortcuts** card
- **THEN** it renders inside a borderless `panel_bg` container (`16px` inner padding, zero outer margin, matching the right column's top and bottom alignment without horizontal divider lines) listing 14 individual read-only rows (`Save equation` -> `Ctrl+S`, `Undo` -> `Ctrl+Z`, `Redo` -> `Ctrl+Y / Ctrl+Shift+Z`, `Select all` -> `Ctrl+A`, `Copy` -> `Ctrl+C`, `Cut` -> `Ctrl+X`, `Paste` -> `Ctrl+V`, `Next placeholder` -> `Ctrl+→`, `Previous placeholder` -> `Ctrl+←`, `Close popup / Exit` -> `Esc`, `Pin selection` -> `Ctrl+D`, `Zone overlay` -> `Alt`, `Switch zone` -> `Ctrl+Tab / Ctrl+Shift+Tab`, `Move within zone` -> `Tab / Shift+Tab`) with each label left-aligned and its borderless `control_bg` shortcut badge right-aligned, and mouse-wheel scrolling over this left column scrolls the outer Settings page

#### Scenario: Right palette table displays enlarged icons and LaTeX commands
- **WHEN** the user views the right `70%` **Palette Shortcuts** list in Settings
- **THEN** it renders inside a matching borderless `panel_bg` container (`16px` inner padding, zero outer margin, `16px` gap from the left column, `500px` vertical scroll viewport, sized to match the fourteen fixed rows) where each row displays its `44.0×28.6` `PaletteAtlas` icon, canonical LaTeX `source` in monospace text (omitting human-readable name labels from the row face while keeping them in hover tooltips and search matching), shortcut button (`Set shortcut` or active chord), and clear (`×`) button when assigned

#### Scenario: Filtering and searching the palette shortcuts table
- **WHEN** the user enters a search query (matching label, LaTeX `source`, or shortcut text) or selects a category filter (`All categories`, `Assigned only`, or a specific palette group from `UI_GROUPS`)
- **THEN** the **Palette Shortcuts** list updates immediately inside the bounded scrollable container to show only matching palette items

### Requirement: Always-visible fixed-width solid scrollbar without button overlap
The **Palette Shortcuts** list SHALL show a fixed-width vertical scrollbar matching the unified Equation canvas scrollbar style whenever its rows overflow. While visible, the scrollbar SHALL reserve dedicated space clear of the row action controls. The list SHALL isolate vertical scrolling at its boundaries.

#### Scenario: Scrollbar stays visible at fixed width and never overlaps row buttons
- **WHEN** the **Palette Shortcuts** list overflows and the pointer is outside the list or hovering over the scrollbar
- **THEN** the solid scrollbar remains visible at a constant width of 6 logical pixels with a 10-logical-pixel gap to the content, clear of the shortcut capture and clear (`×`) buttons, and highlights with the unified `scroll_hover` color on hover (and keeps that tone while dragging) without altering row button or text colors

#### Scenario: A filtered list that fits hides its scrollbar
- **WHEN** a search or filter leaves rows that fit in the **Palette Shortcuts** list
- **THEN** the scrollbar is hidden and the rows can use the space on the right

#### Scenario: Scrolling past the top or bottom of the right list does not scroll Settings
- **WHEN** the pointer is inside the right **Palette Shortcuts** container and the user scrolls up at the top or down at the bottom
- **THEN** scrolling stays inside the list at its boundary, while wheeling over the left column still scrolls **Settings**

### Requirement: Simple default palette shortcut set
The desktop application SHALL ship with a canonical default set of palette shortcuts mapped directly to exact `PALETTE` `source` templates and allow resetting all palette bindings back to that default set.

#### Scenario: Default shortcuts insert canonical palette templates on the Equation canvas
- **WHEN** the application starts with default settings and the **Equation canvas** has focus
- **THEN** pressing any default palette shortcut inserts its canonical `PALETTE` template (`Ctrl+F` for `\frac{#?}{#?}`, `Ctrl+R` for `\sqrt{#?}`, `Ctrl+Shift+R` for `\sqrt[#?]{#?}`, `Ctrl+H` for `^{#?}`, `Ctrl+L` for `_{#?}`, `Ctrl+J` for `_{#?}^{#?}`, `Ctrl+Shift+L` for `\lim_{#? \to #?}`, `Ctrl+I` for `\int`, `Ctrl+Shift+I` for `\int\limits_{#?}^{#?} #?`, `Ctrl+Shift+S` for `\sum\limits_{#?}^{#?} #?`, `Ctrl+Shift+P` for `\prod\limits_{#?}^{#?} #?`, `Ctrl+Shift+M` for `\begin{pmatrix} #? & #? \\ #? & #? \end{pmatrix}`, `Ctrl+Shift+C` for `\begin{cases} #? & #? \\ #? & #? \end{cases}`, `Ctrl+9` for `\left( #? \right)`, and `Ctrl+[` for `\left[ #? \right]`)

#### Scenario: Reset to defaults restores default palette bindings
- **WHEN** the user has modified, added, or cleared palette shortcuts and clicks **Reset to defaults** in Settings
- **THEN** all palette shortcuts revert to the canonical default set, any user-added custom bindings on other palette buttons are cleared, and the change is persisted immediately

### Requirement: Validated key-capture recorder for palette shortcuts
Clicking the shortcut control for a palette entry SHALL enter a key-capture state that accepts `Ctrl`/`Alt`-modified chords or function keys (`F1`–`F12`), rejects bare typing/navigation keys, cancels on `Esc`, clears on `Backspace`/`Delete`, and suppresses global `Ctrl+S` save dispatch while recording.

#### Scenario: Recording a valid shortcut assigns and saves it
- **WHEN** the user clicks the shortcut button for a palette entry with no conflict (for example, assigning `Ctrl+Alt+V` to `\binom{#?}{#?}`)
- **THEN** the new shortcut is bound to that palette entry immediately and saved to settings

#### Scenario: Pressing Esc during recording cancels without modifying bindings
- **WHEN** the user clicks a palette entry to start recording and presses `Esc`
- **THEN** recording exits cleanly and the entry retains its previous shortcut (or remains unassigned)

#### Scenario: Pressing Backspace or Delete during recording clears the binding
- **WHEN** the recorder is active for a palette entry with an existing shortcut and the user presses `Backspace` or `Delete` (or clicks its clear button)
- **THEN** the entry's shortcut is cleared immediately and persisted

#### Scenario: Bare keys without Ctrl, Alt, or function key are rejected
- **WHEN** the recorder is active and the user presses `F`, `Shift+F`, `/`, `^`, or `ArrowLeft`
- **THEN** the key press is not bound to the palette entry and either keeps the recorder waiting or reports that `Ctrl`, `Alt`, or `F1`–`F12` is required

#### Scenario: Pressing Ctrl+S while recording does not trigger Save
- **WHEN** the user starts recording a palette shortcut in Settings and presses `Ctrl+S`
- **THEN** the global Save action is suppressed for that press and `Ctrl+S` is routed into the shortcut conflict check

### Requirement: Conflict-resolution modal for colliding shortcuts
Whenever a newly recorded shortcut collides with an existing binding on another command or palette entry, the desktop application SHALL open a centered **Shortcut conflict** modal allowing cancellation for fixed system collisions or **Cancel**, **Replace**, and **Swap** for palette collisions.

#### Scenario: Colliding with a fixed system shortcut blocks replacement and offers Cancel
- **WHEN** the user records `Ctrl+Z` or `Ctrl+S` for a palette button
- **THEN** the **Shortcut conflict** modal opens identifying the fixed system command (`Undo` or `Save equation`) with only **Cancel**, leaving both bindings unchanged

#### Scenario: Replacing a conflicting palette shortcut reassigns and clears the old button
- **WHEN** `Ctrl+F` is bound to `Fraction` and the user records `Ctrl+F` on `Binomial`, then chooses **Replace** in the **Shortcut conflict** modal
- **THEN** `Binomial` receives `Ctrl+F`, `Fraction` becomes unassigned, and the updated bindings persist immediately

#### Scenario: Swapping conflicting palette shortcuts exchanges both bindings
- **WHEN** `Ctrl+F` is bound to `Fraction` and `Ctrl+R` is bound to `Square root`, and the user records `Ctrl+R` on `Fraction` then chooses **Swap**
- **THEN** `Fraction` receives `Ctrl+R`, `Square root` receives `Ctrl+F`, and both updated bindings persist immediately

#### Scenario: Canceling a conflict modal leaves all shortcuts unchanged
- **WHEN** the **Shortcut conflict** modal is open and the user clicks **Cancel** or presses `Esc`
- **THEN** the modal closes and neither the target entry nor the conflicting entry changes

### Requirement: Equation canvas dispatch and tooltip-only shortcut hints
While the **Equation canvas** has focus, pressing an active palette shortcut SHALL insert its template and update `Recent`, while `LaTeX source` editing stays unaffected; editor action and palette buttons SHALL omit shortcut text or badges from button faces and display shortcuts only in hover tooltips.

#### Scenario: Customizing a shortcut updates Equation canvas insertion and palette tooltip
- **WHEN** the user rebinds `Fraction` from `Ctrl+F` to `Ctrl+Shift+F` and opens the Editor tab
- **THEN** the `Fraction` palette button face displays only its icon without shortcut text, hovering `Fraction` shows `Ctrl+Shift+F` in its tooltip instead of `Ctrl+F`, pressing `Ctrl+Shift+F` on the focused Equation canvas inserts `\frac{#?}{#?}` and records it in `Recent`, and pressing `Ctrl+F` no longer inserts a fraction

#### Scenario: Save button omits shortcut from its label and shows Ctrl+S on hover
- **WHEN** the editor footer renders the Save button in standalone or Office session mode
- **THEN** the primary button label reads `"Save PNG"`, `"Save EMF"`, or `"Save MathML"` (in standalone mode) or `"Save & Return to Document"` (in Office session mode) without `"(Ctrl+S)"` on the button face, and hovering over the primary Save button displays a tooltip containing `Ctrl+S`

#### Scenario: Typing in LaTeX source does not trigger customizable palette template shortcuts
- **WHEN** keyboard focus is inside the **LaTeX source** text box and the user presses a customized palette shortcut
- **THEN** the Equation canvas palette shortcut handler does not intercept or mutate the canvas state out from under the LaTeX text box

### Requirement: Disable global toolkit UI zoom and quit shortcuts
The desktop application SHALL disable built-in global UI-scaling shortcuts (`Ctrl++`, `Ctrl+=`, `Ctrl+-`, `Ctrl+0`, including `Shift`/`Alt` variants) and built-in global quit shortcuts (`Ctrl+Q`, including `Shift`/`Alt` variants) across all rendering backends so customizable chords never rescale the application UI or close the window unexpectedly.

#### Scenario: Global zoom shortcuts do not rescale the desktop UI
- **WHEN** the user presses `Ctrl+-`, `Ctrl++`, `Ctrl+=`, or `Ctrl+0` (with or without `Shift` or `Alt`) anywhere in the desktop application
- **THEN** the global UI scale factor remains `1.0` and the window chrome, sidebar, palette, and footer geometry stay intact

#### Scenario: Palette shortcut bound to Ctrl+Minus or Ctrl+Equals inserts without UI zoom
- **WHEN** the user binds `Ctrl+-` or `Ctrl+=` to a palette entry and presses it while the **Equation canvas** has focus
- **THEN** the assigned palette template is inserted on the Equation canvas and the global UI scale remains unchanged

#### Scenario: Ctrl+Q does not trigger an unintended window close
- **WHEN** the user presses `Ctrl+Q` (or `Ctrl+Shift+Q` / `Ctrl+Alt+Q`) anywhere in the desktop application
- **THEN** no window-close request is emitted by the UI toolkit, and if `Ctrl+Q` is bound to a palette entry and the **Equation canvas** has focus, that template is inserted normally

### Requirement: Suppress Emacs/Readline deletion chords inside text inputs
Text inputs SHALL suppress Readline deletion via `Ctrl+H`, `Ctrl+K`, `Ctrl+U` and `Ctrl+W` while preserving standard editing and plain `Ctrl+Left/Right` placeholder navigation in LaTeX source and inline `\command` input. The editable TikZ code and inline template editors SHALL consume plain `Ctrl+U` for uncomment before suppression. All four shortcuts SHALL remain available on the Equation canvas and in the Settings shortcut recorder.

#### Scenario: Ctrl+H, Ctrl+K, Ctrl+U, and Ctrl+W do not mutate text inputs
- **WHEN** focus is inside the `LaTeX source` box, Settings shortcut search box, inline `\command` input, or an active numeric `DragValue` text field and the user presses `Ctrl+H`, `Ctrl+K`, `Ctrl+U`, or `Ctrl+W`
- **THEN** the text content and cursor selection remain unmodified

#### Scenario: Standard text-editing and clipboard chords remain functional
- **WHEN** focus is inside a text-editing control such as `LaTeX source` and the user presses `Ctrl+Shift+Arrow*`, `Ctrl+Backspace`, `Ctrl+Delete`, `Ctrl+Home`, `Ctrl+End`, or OS clipboard chords (`Ctrl/Shift+Insert`, `Shift+Delete`), or presses `Ctrl+Arrow*` inside ordinary text inputs such as the Settings shortcut search box
- **THEN** cursor movement, word selection, word deletion, and clipboard actions behave normally

#### Scenario: Ctrl+H, Ctrl+K, Ctrl+U, and Ctrl+W remain available on Equation canvas and in Settings recorder
- **WHEN** the user records `Ctrl+H`, `Ctrl+K`, `Ctrl+U`, or `Ctrl+W` in Settings or presses an assigned one on the focused **Equation canvas**
- **THEN** Settings records the chord normally and the Equation canvas dispatches the assigned palette template (such as `Ctrl+H` for `^{#?}`)

#### Scenario: Uncomment works in both TikZ code and inline Template editors
- **WHEN** the user presses `Ctrl+U` in the focused TikZ code or inline Template editor with the caret on a commented line or a selection across several lines
- **THEN** the active editor performs one uncomment operation without deleting preceding text, touching the other buffer, or invoking a palette binding
- **AND** an uncommented line stays intact and `Ctrl+H`, `Ctrl+K` and `Ctrl+W` remain suppressed

#### Scenario: Other text controls retain deletion suppression
- **WHEN** another text box outside the TikZ editor (such as LaTeX source or Settings search) has focus and the user presses `Ctrl+U`
- **THEN** its text remains unmodified

### Requirement: Reject preserved editing, clipboard, and navigation shortcuts in Settings
The desktop Settings shortcut recorder and persisted shortcut parser SHALL disallow binding palette shortcuts to preserved text-editing, clipboard, and navigation chords (`Ctrl+Arrow*`, `Ctrl+Backspace`, `Ctrl+Delete`, `Ctrl+Home`, `Ctrl+End`, `Ctrl+Insert`, `Shift+Insert`, `Shift+Delete`, `Tab`, `Shift+Tab`, `Enter`, `Space`, and `Esc`).

#### Scenario: Preserved editing, clipboard, and navigation chords are rejected during Settings recording
- **WHEN** the Settings shortcut recorder is active for a palette entry and the user presses `Ctrl+ArrowLeft`, `Ctrl+ArrowRight`, `Ctrl+Backspace`, `Ctrl+Delete`, `Ctrl+Home`, `Ctrl+End`, `Ctrl+Insert`, `Shift+Insert`, `Shift+Delete`, `Tab`, `Shift+Tab`, `Enter`, or `Space`
- **THEN** no shortcut is bound to that palette entry and Settings either opens the reserved-system conflict modal (for OS clipboard events) or displays a reserved-key validation hint while keeping existing bindings unchanged

#### Scenario: Persisted shortcut overrides containing reserved editing or navigation chords are ignored
- **WHEN** `settings.json` contains a palette shortcut override value such as `"Ctrl+ArrowLeft"`, `"Ctrl+Backspace"`, `"Ctrl+Home"`, `"Ctrl+Insert"`, `"Shift+Insert"`, `"Shift+Delete"`, or `"Tab"`
- **THEN** `ShortcutChord::parse` and `ShortcutMap::from_overrides` ignore that override without binding it

### Requirement: Fixed system pin shortcut
Pin selection SHALL use fixed Ctrl+D. Settings SHALL display it read-only in the left system shortcut column, without a separate editor. Palette assignment SHALL reject this reserved chord. Obsolete pin_shortcut customization and conflicting legacy palette overrides SHALL not replace the system action.

#### Scenario: Fixed shortcut in Settings
- **WHEN** the user opens Keyboard Shortcuts in Settings
- **THEN** Pin selection and Ctrl+D appear as a read-only row in the left table and no Apply shortcut control is shown

#### Scenario: Reserved assignment
- **WHEN** the user tries to assign Ctrl+D to a palette template
- **THEN** the standard reserved-system conflict is reported and pinning keeps its fixed binding

#### Scenario: Legacy customization
- **WHEN** stored preferences contain a custom pin_shortcut or a palette Ctrl+D assignment
- **THEN** the fixed pin binding remains active and the conflicting legacy customization is ignored

### Requirement: Stable shortcut results while scrolling
The Keyboard Shortcuts view SHALL reuse unchanged search and category results during scrolling. A committed change affecting the results SHALL take effect in the next displayed view, including while the user is scrolling.

#### Scenario: Browsing an open category menu
- **WHEN** All categories is active and the user scrolls the open filter menu without selecting a new category
- **THEN** the table behind the menu retains its results, selection and scroll position
- **AND** browsing the menu causes no repeated full catalog filtering

#### Scenario: Scrolling the shortcut table
- **WHEN** the user scrolls a filtered list without changing its query, category, language or shortcuts
- **THEN** newly visible rows display the correct previews, bindings and actions without repeating a full search

#### Scenario: Updating a filter or binding while scrolled
- **WHEN** a search, committed category choice, language switch, assignment, clear, conflict resolution or reset changes the matching rows
- **THEN** the table immediately shows the current matches in catalog display order and keeps the scroll position within the new bounds
- **AND** an empty result set shows the localized empty state with no stale rows or row actions

### Requirement: On-demand update check triggered only from About
The desktop application SHALL check for updates only when the user explicitly clicks the **Check for updates** control in the **About** tab, and SHALL NOT perform automatic update checks at startup, on tab navigation, or via modal popups.

#### Scenario: Startup and tab navigation remain offline
- **WHEN** the user launches the desktop application or switches between **Editor**, **TikZ**, **Batch DOCX**, **Settings**, and **About** without clicking **Check for updates**
- **THEN** the application MUST NOT initiate any outbound network request to GitHub

#### Scenario: Clicking Check for updates runs asynchronously without blocking UI
- **WHEN** the user clicks **Check for updates** in the **About** tab
- **THEN** the application starts the check on a background thread, transitions the About update status to a checking state, disables duplicate triggers while in flight, and keeps the GUI responsive

### Requirement: Stable-only GitHub Release evaluation and SemVer comparison
With prerelease updates disabled, the checker SHALL query EqnTide's GitHub `/releases/latest` endpoint and reject drafts, prerelease payloads, and prerelease tags. With prerelease updates enabled, it SHALL consider published stable and prerelease versions. In either mode it SHALL offer only an eligible version strictly above the running version by full SemVer precedence, selecting the highest eligible version when evaluating a release listing.

#### Scenario: Newer stable release is detected
- **WHEN** GitHub returns a non-draft, non-prerelease tag such as `v0.12.0` whose `(major, minor, patch)` version is strictly greater than the running version
- **THEN** the About view reports an available update with the remote version tag

#### Scenario: Running version matches or exceeds latest stable release
- **WHEN** the running application is a stable build and GitHub returns a stable tag equal to or older than the running `(major, minor, patch)` version
- **THEN** the About view reports that the installed version is up to date

#### Scenario: Stable release matching a running pre-release is detected as an update
- **WHEN** the running application is a pre-release build such as `0.12.0-beta.1` and GitHub returns the non-draft, non-prerelease stable tag `v0.12.0`
- **THEN** the About view reports `v0.12.0` as an available update

#### Scenario: Running pre-release version exceeds latest stable release
- **WHEN** the running application is a pre-release build such as `0.12.0-beta.1` and GitHub returns an older stable tag such as `v0.11.0`
- **THEN** the About view reports that the installed version is up to date

#### Scenario: Prerelease or malformed release tags are not offered as updates
- **WHEN** prerelease updates are disabled and a release payload is marked `draft` or `prerelease`, or has a non-stable or unparseable tag (e.g. `v0.12.0-rc.1`)
- **THEN** the update checker MUST NOT treat it as an available stable update

#### Scenario: Opt-in permits stable to newer prerelease
- **WHEN** the running version is `1.13.2`, prerelease updates are enabled, and the highest published eligible release is `v1.14.0-beta.1`
- **THEN** the checker offers `v1.14.0-beta.1`

#### Scenario: Prerelease identifiers use numeric SemVer precedence
- **WHEN** prerelease updates are enabled and the running version is `1.14.0-beta.2` with published `v1.14.0-beta.10`
- **THEN** the checker offers `v1.14.0-beta.10`

#### Scenario: Release selection is independent of publication order
- **WHEN** prerelease updates are enabled and the published releases include `v1.14.0-rc.1`, `v1.14.0-beta.10`, and `v1.13.3` in any order
- **THEN** the checker selects `v1.14.0-rc.1` if it is strictly newer than the installed version

#### Scenario: Equal and older candidates never become updates
- **WHEN** every eligible release has SemVer precedence equal to or below the installed version
- **THEN** the checker reports that the installed version is up to date, regardless of the checkbox state
- **AND** `1.14.0 stable` never updates to `1.14.0-beta.1`

#### Scenario: Draft and malformed entries do not hide valid releases
- **WHEN** the prerelease-enabled release listing contains draft entries or unparseable tags alongside valid newer releases
- **THEN** those invalid entries are excluded and the highest valid eligible version is evaluated normally

#### Scenario: Paginated release results contain a higher version on a later page
- **WHEN** the prerelease-enabled release listing has multiple pages and a later page contains the highest eligible version
- **THEN** the checker considers that page before selecting the update
- **AND** a failed page request produces a retryable inline error instead of a partial up-to-date result

### Requirement: Inline About feedback and safe browser download link
The **About** tab SHALL display update check and self-update results inline (`Checking`, `Up to date`, `Update available`, `Downloading`, `Verifying`, `Installing`, or `Error`), provide **Update & Restart** for eligible releases alongside a validated `https://` GitHub **Release notes** link, and fall back to opening a validated `https://` GitHub release or installer URL in the user's system browser when in-app updating is unavailable.

#### Scenario: Windows update action prefers the NSIS Setup installer asset
- **WHEN** an update is available on Windows and the release payload includes an HTTPS asset URL ending in `-setup.exe` under `https://github.com/`
- **THEN** an eligible installation offers **Update & Restart** using that installer (with `SHA256SUMS.txt` verification), and browser fallback opens that installer URL (or the validated release `html_url` if no matching setup asset exists)

#### Scenario: Linux update action opens the release page
- **WHEN** an update is available on Linux and in-app self-update is unavailable (such as a dev build, missing `pkexec`, or missing `SHA256SUMS.txt`/matching asset)
- **THEN** clicking the update action opens the validated release `html_url` on GitHub so the user can choose `.deb`, `.rpm`, or `.tar.gz`, while eligible `.deb`, `.rpm`, or portable `.tar.gz` installations offer **Update & Restart** for their matching verified asset

#### Scenario: Untrusted or non-HTTPS URLs are rejected
- **WHEN** a release payload contains a `html_url` or asset `browser_download_url` that does not start with `https://github.com/`
- **THEN** the application MUST ignore that URL rather than passing it to the downloader or system URL handler

#### Scenario: Network, HTTP, or rate-limit errors fail gracefully inline
- **WHEN** the GitHub check or download request fails due to offline state, timeout, non-2xx HTTP status (including 403/429 rate limit), or invalid JSON
- **THEN** the About view displays a concise inline error message and allows the user to retry or open GitHub Releases without crashing or showing a modal dialog

### Requirement: Stable GitHub Release workflow publication
The release publication workflow SHALL publish clean `vX.Y.Z` tags as stable GitHub Releases (`prerelease: false`) so GitHub's `/releases/latest` endpoint resolves newly published stable releases, while marking hyphenated pre-release tags containing `-` (e.g. `v0.12.0-beta.1`) as `prerelease: true`.

#### Scenario: Stable tag is discoverable via latest-release endpoint
- **WHEN** `.github/workflows/release.yml` publishes a clean stable tag without `-` (e.g. `v0.12.0`)
- **THEN** `prerelease` evaluates to `false`, making the release visible to `/repos/vananh2801/eqntide/releases/latest`

#### Scenario: Pre-release tag stays marked as prerelease
- **WHEN** `.github/workflows/release.yml` publishes a tag containing `-` (e.g. `v0.12.0-beta.1`)
- **THEN** `prerelease` evaluates to `true`, preventing the pre-release from overwriting `/repos/vananh2801/eqntide/releases/latest`

### Requirement: Build-time pre-release version identity in About and CLI
When the desktop application is built from a tagged pre-release matching its crate `X.Y.Z` version (such as `v0.12.0-beta.1`), the application SHALL display the full pre-release version string (e.g. `0.12.0-beta.1`) in the **About** header, **About** up-to-date status text, and `--version` output while keeping crate manifests at clean `X.Y.Z`.

#### Scenario: Pre-release tag build displays the pre-release suffix
- **WHEN** `eqntide-desktop` is built for release tag `v0.12.0-beta.1` with crate version `0.12.0`
- **THEN** the **About** view header shows `EqnTide 0.12.0-beta.1`, the up-to-date message references `EqnTide 0.12.0-beta.1`, and `eqntide-desktop --version` prints `eqntide-desktop 0.12.0-beta.1`

#### Scenario: Untyped or mismatched tag falls back to crate version
- **WHEN** `eqntide-desktop` is built without a matching release tag or when a tag's `X.Y.Z` base does not match the crate version
- **THEN** the application displays the clean crate `X.Y.Z` version without failing the build

### Requirement: About external links dispatch to an active system browser handler
The **About** tab SHALL wire its external browser actions—including the **GitHub** repository hyperlink, **Open release** / **Download**, **Release notes**, and **Open Releases**—to an enabled platform URL handler so clicking any validated link invokes the user's system browser across all desktop renderer backends.

#### Scenario: Clicking the About GitHub repository link opens the repository page
- **WHEN** the user clicks the **GitHub** repository hyperlink in the **About** tab
- **THEN** the desktop application dispatches the repository URL to the enabled platform URL handler so the system browser opens the repository page

#### Scenario: Clicking an About release or error action opens the validated URL in the browser
- **WHEN** the user clicks **Open release**, **Download**, **Release notes**, or **Open Releases** in the **About** tab with a trusted GitHub URL
- **THEN** the desktop application both emits the URL command and routes it through an active system browser integration rather than dropping it as a disabled-feature no-op

### Requirement: In-app update download with progress, cancellation, and SHA-256 verification
When a newer release eligible under the selected prerelease preference includes a matching platform installer/archive and a trusted `SHA256SUMS.txt` manifest, the desktop application SHALL allow the user to trigger an in-app download on a background thread showing inline progress and a **Cancel** control, enforcing HTTPS and a strict GitHub asset redirect host allowlist, writing atomically under `<data_local_dir>/updates/`, and verifying the SHA-256 digest before executing any installer.

#### Scenario: Downloading update streams progress and verifies SHA-256 before install
- **WHEN** the user clicks **Update & Restart** for an eligible release
- **THEN** the desktop application downloads `SHA256SUMS.txt` and the matching platform asset over HTTPS (allowing redirects only to trusted GitHub asset hosts), displays download progress inline, and proceeds to installation only after the computed SHA-256 matches `SHA256SUMS.txt`

#### Scenario: SHA-256 mismatch aborts installation and removes the staged file
- **WHEN** the downloaded installer or archive does not match its expected digest in `SHA256SUMS.txt`
- **THEN** the application deletes the downloaded file, MUST NOT execute it, and displays an inline verification error with retry and browser fallback options

#### Scenario: Untrusted redirect host is rejected during download
- **WHEN** a download request redirects to a non-HTTPS URL or a host outside the trusted GitHub asset allowlist
- **THEN** the downloader aborts immediately without saving or executing the response and displays an inline error

#### Scenario: Cancelling a download stops transfer and cleans up temporary files
- **WHEN** the user clicks **Cancel** while an update is downloading
- **THEN** the background transfer stops promptly, partial temporary files are removed, and the About view returns to the `Available` state

### Requirement: Cross-platform automatic installation and restart handoff
After SHA-256 verification succeeds, the desktop application SHALL install the update according to the detected runtime installation mode (Windows NSIS `/S /RESTART /D=<install_dir>`, Linux `.deb` via `pkexec`, Linux `.rpm` via `pkexec`, or Linux portable `.tar.gz` atomic extraction and replacement), release its single-instance lock before spawning or handing off to the new binary, and fall back to opening the release page on dev builds or unsupported installs.

#### Scenario: Windows installation invokes silent NSIS with `/RESTART` and exits cleanly
- **WHEN** SHA-256 verification passes on a Windows installation
- **THEN** the desktop application invokes the verified `-setup.exe` with `/S /RESTART /D=<current_install_dir>` (triggering UAC), releases its single-instance lock, and exits once elevation succeeds so the installer replaces files and relaunches the desktop app non-elevated

#### Scenario: Linux DEB and RPM installations elevate via pkexec and restart cleanly
- **WHEN** SHA-256 verification passes on a Linux `.deb` or `.rpm` system package installation
- **THEN** the desktop application installs the package via `pkexec` (`apt-get -o APT::Sandbox::User=root install -y` / `dpkg -i` for DEB; `rpm -U --replacepkgs --nosignature` for RPM), releases its single-instance lock upon exit code `0`, spawns the updated `/usr/bin/eqntide-desktop`, and exits

#### Scenario: Linux portable `.tar.gz` extracts safely, refreshes add-ins, and restarts
- **WHEN** SHA-256 verification passes on a user-writable Linux portable installation
- **THEN** the desktop application validates all archive entries against path traversal and escaping symlinks, atomically updates the portable directory, refreshes WPS add-ins and user bridge service when configured, releases its single-instance lock, spawns the updated binary, and exits

#### Scenario: Cancelling UAC or Polkit elevation keeps the application running
- **WHEN** the user cancels the Windows UAC prompt or Linux Polkit (`pkexec`) password dialog during installation
- **THEN** the desktop application remains open, transitions back to the `Available` state with a concise cancellation notice, and allows retrying

#### Scenario: Dev builds or releases without `SHA256SUMS.txt` fall back to browser link
- **WHEN** the app runs from a Cargo `target/` build directory, lacks `pkexec` on a system Linux install, or the remote release omits `SHA256SUMS.txt` or a matching platform asset
- **THEN** the About view offers the existing **Open release** browser button instead of attempting self-modification

### Requirement: Active session guard and update cache cleanup
Before restarting to apply an update, the desktop application SHALL warn and require explicit confirmation if an Office editing session is active or an unsaved equation draft exists, and SHALL clean up stale downloaded files in `<data_local_dir>/updates/` on startup.

#### Scenario: Active Office session or unsaved draft prompts confirmation before updating
- **WHEN** the user clicks **Update & Restart** while an Office session is active or the canvas/LaTeX draft has unsaved edits
- **THEN** the About view displays an inline warning requiring explicit confirmation before downloading/restarting

#### Scenario: Stale downloaded installers are cleaned on next launch
- **WHEN** the desktop application starts up and `<data_local_dir>/updates/` contains files left over from a prior update
- **THEN** the application removes those stale files best-effort without affecting startup or user settings

### Requirement: Windows elevated update launch resolves verified PowerShell path
When launching elevated NSIS self-updates on Windows via `-Verb RunAs`, the desktop updater SHALL resolve PowerShell exclusively from the verified absolute `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe` path and SHALL refuse to search `PATH` or the current working directory if `SystemRoot` is missing, relative, or does not contain the executable.

#### Scenario: Valid absolute SystemRoot resolves Windows PowerShell executable
- **WHEN** `SystemRoot` is an absolute path containing `System32\WindowsPowerShell\v1.0\powershell.exe`
- **THEN** the Windows updater invokes that verified absolute executable path with `-EncodedCommand` and `CREATE_NO_WINDOW`

#### Scenario: Missing or relative SystemRoot aborts elevation without PATH fallback
- **WHEN** `SystemRoot` is unset, relative, or lacks `System32\WindowsPowerShell\v1.0\powershell.exe`
- **THEN** the Windows updater returns an error without invoking bare `powershell.exe` from `PATH` or the current working directory

### Requirement: Explicit prerelease update preference in About
The About Updates section SHALL show an `Include prerelease updates` checkbox below the update-check controls. Changing it SHALL persist the choice and clear previous check results without initiating a network request. The checkbox SHALL be disabled while checking, downloading, verifying, or installing an update.

#### Scenario: Toggling prerelease eligibility remains offline
- **WHEN** the user toggles the checkbox while the updater is idle or displaying a completed check result
- **THEN** the choice is saved and the updater returns to its idle check control without issuing a network request
- **AND** a release offered under the previous choice is no longer actionable until another explicit check

#### Scenario: Busy update operation keeps its selected policy
- **WHEN** an update is checking, downloading, verifying, or installing
- **THEN** the checkbox remains visible but disabled and the active operation keeps its original policy

### Requirement: Compact download status with megabyte counts
The About download view SHALL omit the progress bar and place Cancel beside the download status with vertically centered alignment when width permits. Every displayed byte count SHALL use MB rounded to one decimal place, including small and zero values. When total size is unknown or zero, the view SHALL show only the downloaded amount and omit the percentage and total.

#### Scenario: Known total renders a centered status and cancellation row
- **WHEN** an update is downloading with a positive known total size and sufficient horizontal space
- **THEN** the view displays version, percentage, downloaded and total MB with one decimal place alongside a vertically centered Cancel button
- **AND** no progress bar is rendered

#### Scenario: Small and zero byte counts retain MB formatting
- **WHEN** the download begins or fewer than one megabyte has arrived
- **THEN** the displayed amount uses one decimal place and the MB unit, including `0.0 MB`, without switching to B or KB

#### Scenario: Unknown total retains usable cancellation
- **WHEN** the total download size is unknown or zero
- **THEN** the view displays the downloaded amount in MB and Cancel without an invented total, percentage, or progress bar

#### Scenario: Narrow windows keep download controls accessible
- **WHEN** the window cannot fit the status and Cancel on one row
- **THEN** the status and button wrap without horizontal clipping and Cancel remains operable

### Requirement: Full prerelease identity in update metadata
The updater SHALL retain the full selected version including prerelease identifiers in available-update text, download and installation status, and platform asset matching. It SHALL apply the same trusted URL, checksum, session guard, and installer eligibility rules to prereleases as to stable releases.

#### Scenario: Prerelease suffix survives through installer selection
- **WHEN** an eligible release is `v1.14.0-beta.10`
- **THEN** About displays `1.14.0-beta.10` throughout the update operation
- **AND** version-specific package selection uses the full version, including `eqntide-1.14.0-beta.10-windows-x64-setup.exe` on Windows and `eqntide-1.14.0-beta.10-linux-x64.{deb,rpm,tar.gz}` on Linux

#### Scenario: Missing eligible installer keeps browser fallback
- **WHEN** a newer prerelease lacks the matching platform asset or checksum manifest
- **THEN** the updater uses its validated browser fallback rather than attempting an unverified installation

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
