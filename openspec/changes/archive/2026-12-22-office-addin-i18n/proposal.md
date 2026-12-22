# Proposal

## Why

EqnTide desktop and online add-in notification dialogs already support English (`en`), Vietnamese (`vi`), and Russian (`ru`), yet all four Office/WPS add-ins still display hardcoded English Ribbon labels, tooltips, status/progress text, and offline fallback alerts (`MsgBox`/`alert()`). Localizing all four add-ins so they follow the saved EqnTide desktop language delivers a consistent multilingual experience both when the local bridge is running and when it is offline.

## What Changes

- Add per-language add-in translation catalogs (`locales/{en,vi,ru}/addin.json`) covering Ribbon group/button labels, screentips, supertips, and status/progress messages, using consistent localized terminology (`Chuyển đổi LaTeX` / `Chuyển đổi hàng loạt` in Vietnamese; `Преобразовать LaTeX` / `Пакетная обработка` in Russian) and aligning `addin_dialog.*` references in `locales/{vi,ru}/desktop.json`.
- Sync the active desktop language (`en`, `vi`, or `ru`) from EqnTide desktop/settings startup and save paths to a lightweight per-user `<data_local_dir>/ui.language` file (beside `bridge.token`) without modifying WPS `jsaddons` directories, enabling instant offline reads without parsing versioned `settings.<ver>.json` files or triggering WPS add-in integrity re-confirmation popups.
- Add a deterministic locale generator and verification script (`scripts/sync_addin_locales.py`) that compiles `locales/{en,vi,ru}/addin.json` and `addin_dialog.*` into:
  - Pure-ASCII `ChrW$` VBA lookup blocks inside `addins/word/EqnTide.bas` and `addins/powerpoint/EqnTide.bas` (preserving MS-OVBA ASCII compliance) and rebuild `EqnTide.dotm` and `EqnTide.ppam`.
  - UTF-8 `addins/wps-docs/scripts/i18n.js` and `addins/wps-slides/scripts/i18n.js` for WPS Writer and WPS Presentation.
- Switch Microsoft Word (`customUI14.xml`), Microsoft PowerPoint (`customUI14.xml`), WPS Writer (`ribbon.xml`), and WPS Presentation (`ribbon.xml`) Ribbon groups and buttons to dynamic `getLabel`, `getScreentip`, and `getSupertip` callbacks (keeping the brand tab label `EqnTide`), loading the persisted language at add-in startup so desktop language changes take effect when Office/WPS restarts.
- Localize offline bridge fallback dialogs across all four add-ins and replace VBA `MsgBox` fallback calls with Win32 `MessageBoxW` (`StrPtr`) on Windows so Vietnamese and Russian Unicode render cleanly on any Windows system codepage.
- Localize Word `StatusBar` progress text and WPS Writer progress taskpane phase text.

## Capabilities

### New Capabilities

- `office-addin-i18n`: Single-source-of-truth three-language (`en`, `vi`, `ru`) localization across Word, PowerPoint, WPS Writer, and WPS Presentation add-ins, covering offline desktop-language synchronization, startup-loaded dynamic Ribbon labels/tooltips applied on host restart, localized status/progress indicators, and pure-ASCII VBA `ChrW$` / Unicode `MessageBoxW` generation and rendering.

### Modified Capabilities

- `office-addin-dialogs`: Offline bridge fallback alerts in Word, PowerPoint, WPS Writer, and WPS Presentation localize into the active EqnTide desktop language (`en`, `vi`, `ru`) using Unicode-safe presentation (`MessageBoxW` in VBA, UTF-8 `alert()` in WPS) instead of always displaying English text.
- `desktop-i18n`: Desktop startup and settings persistence synchronize the active language code to `<data_local_dir>/ui.language` (outside WPS `jsaddons`), and `locales/{en,vi,ru}/` includes `addin.json` with harmonized `Toggle LaTeX` button terminology in `addin_dialog.*`.

## Impact

- `locales/{en,vi,ru}/addin.json` (new) and `locales/{vi,ru}/desktop.json` (harmonized `addin_dialog.*` references)
- `crates/eqntide/src/config/paths.rs`, `crates/eqntide-bridge/src/server/auth.rs`, `crates/eqntide-bridge/src/server/addin_assets.rs`, and `apps/desktop/src/app/` (sync `<data_local_dir>/ui.language` without mutating WPS `jsaddons` directories)
- `scripts/sync_addin_locales.py` (new generator + `--check` drift verifier with Windows CRLF and UTF-8 handling)
- `addins/word/` (`build_dotm.py`, `EqnTide.bas`, rebuilt `EqnTide.dotm`)
- `addins/powerpoint/` (`build_ppam.py`, `EqnTide.bas`, rebuilt `EqnTide.ppam`)
- `addins/wps-docs/` (`ribbon.xml`, `index.html`, `main.js`, `scripts/i18n.js`, `scripts/ribbon.js`, `scripts/bridge.js`, `scripts/equation_to_latex.js`, `scripts/latex_to_equation.js`)
- `addins/wps-slides/` (`ribbon.xml`, `index.html`, `main.js`, `scripts/i18n.js`, `scripts/ribbon.js`, `scripts/bridge.js`)
- `scripts/install/install-addin.sh` and `scripts/install/install-addin.ps1` (clean up any legacy `ui-language.js` inside WPS `jsaddons`)
- Automated test suites: Rust (`cargo test`), Python (`tests/python/test_word_ribbon.py`, `tests/python/test_powerpoint_ribbon.py`, `tests/python/test_addin_locales.py`), and WPS (`tests/wps/helpers/i18n.js`, `tests/wps/test_entry_scripts.js`, `tests/wps/test_wps_ribbon.js`, `tests/wps/test_wps_insertion.js`, `tests/wps/test_wps_slides.js`)
