# desktop-i18n Specification

## Purpose

Provides an extensible, single-source-of-truth desktop localization architecture (`locales/`) supporting full English, Vietnamese, and Russian UI and catalog translations, live language switching from Settings, and safe per-key fallback to English.

## Requirements

### Requirement: Single-source-of-truth locale catalog structure
The repository SHALL store all desktop UI and catalog translations under a dedicated `locales/` directory containing a `manifest.json` language registry and per-language JSON catalog files (`desktop.json` and `palette.json`), enabling developers to add, edit, or remove languages and keys without duplicating translation data across source modules.

#### Scenario: Adding a new language requires only locale catalog data
- **WHEN** a developer adds a new language entry to `locales/manifest.json` along with its `locales/<code >/desktop.json` and `locales/<code >/palette.json` files and rebuilds `eqntide-desktop`
- **THEN** the new language is registered automatically in the desktop `Language` enum, Settings selector, and persistence layer without modifying UI rendering logic

#### Scenario: Removing or mistyping a key fails at compile or test time
- **WHEN** a developer removes a key from `locales/en/desktop.json` while a desktop UI module still references it, or introduces an unknown key or mismatched placeholder in a non-English locale file
- **THEN** compilation or the automated localization validation test fails immediately identifying the offending key

### Requirement: Full English, Vietnamese, and Russian desktop localization
The desktop application SHALL ship complete English (`en`, default), Vietnamese (`vi`), and Russian (`ru`) translations covering all user-facing UI strings (window title, navigation, equation canvas, LaTeX source box, popups, pinned formulas, batch DOCX, Settings and tooltips, Keyboard Shortcuts, About/updates, dialogs, standalone add-in notification dialogs, and status messages) as well as all palette category labels and catalog symbol, template, and command labels.

#### Scenario: Switching to Vietnamese or Russian translates the entire desktop UI immediately
- **WHEN** the user selects `Tiếng Việt` or `Русский` under **Language** in **Settings**
- **THEN** every visible desktop view, control label, tooltip, modal dialog, status message, palette group, catalog item label, and the window title updates immediately to the selected language without restarting the application

#### Scenario: Switching back to English restores canonical English text
- **WHEN** the user switches **Language** from `Tiếng Việt` or `Русский` back to `English`
- **THEN** all desktop UI strings, catalog labels, tooltips, and the window title immediately return to English

#### Scenario: Add-in notification dialogs follow the saved desktop language
- **WHEN** an Office or WPS add-in posts a structured notice while the saved desktop language is English, Vietnamese, or Russian
- **THEN** `eqntide-desktop --dialog` renders the notification title, message, conversion count labels, and action buttons in that language

### Requirement: Per-key fallback to English for partial translations
When a non-English locale omits a key or leaves a catalog label untranslated, the desktop localization layer SHALL fall back cleanly to the English (`en`) string for that key while rendering all other translated keys in the active language.

#### Scenario: Missing key in a partial locale falls back to English
- **WHEN** a lookup requests a desktop or palette key not defined in a non-English locale
- **THEN** the lookup returns the corresponding English text rather than panicking, showing an empty string, or leaking a raw internal key

### Requirement: Language selector card in Settings
The Settings view SHALL display a **Language** card positioned directly after **Appearance** (`Light` / `Dark`) and before **Icon style**, presenting each registered language as a selectable option button labeled with its native display name (e.g., `English`, `Tiếng Việt`, `Русский`) styled identically to the other Settings option selectors and with hover tooltips on each language button.

#### Scenario: Language card appears directly after Appearance with selectable buttons
- **WHEN** the user opens **Settings**
- **THEN** the **Language** card appears immediately below **Appearance** with selectable option buttons for `English` (selected by default on fresh install), `Tiếng Việt`, and `Русский`, styled consistently with `Light` / `Dark`

### Requirement: Localized search in Keyboard Shortcuts and command completion
When a non-English language is active, Keyboard Shortcuts search and LaTeX command completion SHALL continue matching LaTeX control words and canonical English labels while also matching localized labels.

#### Scenario: Searching by localized or English label finds matching shortcuts
- **WHEN** the active language is Vietnamese or Russian and the user searches in **Keyboard Shortcuts** using either a localized label substring, an English label substring, or a LaTeX command
- **THEN** the matching palette shortcut rows are displayed

### Requirement: Consistent UI and mathematical terminology across locales
All shipped locale catalogs (`en`, `vi`, `ru`) SHALL use one consistent term per UI concept (`Equation canvas` / `equation canvas`, `LaTeX source` / `LaTeX source box`, `palette item`, `shortcut`, `background image`, `solid background`, `pinned formula`, `slot`) and consistent mathematical terminology across `desktop.json` and `palette.json`.

#### Scenario: Shipped locale catalogs use consistent UI surface and action terms
- **WHEN** desktop tooltips, hints, settings labels, dialogs, and palette labels are displayed in English, Vietnamese, or Russian
- **THEN** each recurring UI surface and action uses its standardized term consistently across views and tooltips
