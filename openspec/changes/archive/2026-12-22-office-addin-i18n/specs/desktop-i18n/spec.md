# Spec Delta

## MODIFIED Requirements

### Requirement: Single-source-of-truth locale catalog structure
The repository SHALL store all desktop UI, catalog, and Office/WPS add-in translations under `locales/` containing `manifest.json` and per-language JSON catalog files (`desktop.json`, `palette.json`, and `addin.json`), enabling developers to add, edit, or remove languages and keys without duplicating translation sources across Rust, VBA, or JavaScript modules.

#### Scenario: Adding a new language requires only locale catalog data
- **WHEN** a developer adds a new language entry to `locales/manifest.json` along with its `locales/<code >/desktop.json`, `locales/<code >/palette.json`, and `locales/<code >/addin.json` files and runs the add-in locale sync script and build
- **THEN** the new language is registered in desktop Settings and available for add-in locale generation without duplicating manual translation tables

#### Scenario: Removing or mistyping a key fails at compile or test time
- **WHEN** a developer removes a key from `locales/en/desktop.json` or `locales/en/addin.json` while a UI module or add-in references it, or introduces an unknown key or mismatched placeholder in a non-English locale file
- **THEN** compilation or the automated localization validation test fails immediately identifying the offending key

### Requirement: Full English, Vietnamese, and Russian desktop localization
The desktop application SHALL ship complete English (`en`, default), Vietnamese (`vi`), and Russian (`ru`) translations covering all user-facing UI strings, palette labels, and standalone add-in notification dialogs, and SHALL synchronize the active language code to `<data_local_dir>/ui.language` on startup and settings save without modifying installed WPS `jsaddons` directories.

#### Scenario: Switching to Vietnamese or Russian translates the entire desktop UI immediately
- **WHEN** the user selects `Tiếng Việt` or `Русский` under **Language** in **Settings**
- **THEN** every visible desktop view, control label, tooltip, modal dialog, status message, palette group, catalog item label, and the window title updates immediately to the selected language without restarting the application
- **AND** `<data_local_dir>/ui.language` is updated with the selected language code without modifying WPS `jsaddons` directories

#### Scenario: Switching back to English restores canonical English text
- **WHEN** the user switches **Language** from `Tiếng Việt` or `Русский` back to `English`
- **THEN** all desktop UI strings, catalog labels, tooltips, and the window title immediately return to English
- **AND** `<data_local_dir>/ui.language` updates to `en` without modifying WPS `jsaddons` directories

#### Scenario: Add-in notification dialogs follow the saved desktop language
- **WHEN** an Office or WPS add-in posts a structured notice while the saved desktop language is English, Vietnamese, or Russian
- **THEN** `eqntide-desktop --dialog` renders the notification title, message, conversion count labels, and action buttons in that language

### Requirement: Consistent UI and mathematical terminology across locales
All shipped locale catalogs (`en`, `vi`, `ru`) SHALL use one consistent term per UI concept across `desktop.json`, `palette.json`, and `addin.json`, including matching Ribbon action names (`Toggle LaTeX` / `Chuyển đổi LaTeX` / `Преобразовать LaTeX` and `Batch Converter` / `Chuyển đổi hàng loạt` / `Пакетная обработка`) between Ribbon UI and add-in notification messages.

#### Scenario: Shipped locale catalogs use consistent UI surface and action terms
- **WHEN** desktop tooltips, hints, settings labels, dialogs, palette labels, and Office/WPS Ribbon labels or notices are displayed in English, Vietnamese, or Russian
- **THEN** each recurring UI surface and action uses its standardized term consistently across desktop and add-in catalogs
