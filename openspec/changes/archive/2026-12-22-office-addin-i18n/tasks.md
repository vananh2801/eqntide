# Tasks

## 1. Locale Catalogs & Synchronization Tooling

- [x] 1.1 Create `locales/en/addin.json`, `locales/vi/addin.json`, and `locales/ru/addin.json` with Ribbon group labels, button labels (`Chuyển đổi LaTeX` / `Chuyển đổi hàng loạt`; `Преобразовать LaTeX` / `Пакетная обработка`), screentips, supertips, and status/progress messages, and harmonize `addin_dialog.*` references in `locales/vi/desktop.json` and `locales/ru/desktop.json`; verify JSON validity and `cargo test -p eqntide-desktop --locked` i18n checks pass.
- [x] 1.2 Create `scripts/sync_addin_locales.py` supporting generation and `--check` drift validation for pure-ASCII `ChrW$` VBA lookup blocks (Word & PowerPoint) and UTF-8 JS catalogs (`addins/wps-docs/scripts/i18n.js` & `addins/wps-slides/scripts/i18n.js`), plus unit tests in `tests/python/test_addin_locales.py` verifying key/placeholder parity, `ChrW$` round-trip decoding, and `--check` drift detection.

## 2. Offline Language Indicator Sync (Rust & Installers)

- [x] 2.1 Add `ui_language_path()` in `crates/eqntide/src/config/paths.rs`, add atomic `sync_ui_language()` / `sync_ui_language_in()` in `crates/eqntide-bridge/src/server/auth.rs` writing only `<data_local_dir>/ui.language` (never mutating WPS `jsaddons` directories, and keeping `bridge-token.js` untouched when unchanged), and block `ui-language.js` from HTTP static serving in `crates/eqntide-bridge/src/server/addin_assets.rs`; verify with unit tests in `eqntide` and `eqntide-bridge`.
- [x] 2.2 Call language indicator synchronization on `eqntide-desktop` startup (after loading/migrating settings) and whenever settings are saved (`apps/desktop/src/settings/` and `apps/desktop/src/app/settings_ui.rs`), and add tests verifying `ui.language` updates immediately on `en` / `vi` / `ru` switches without writing temporary leftover files.
- [x] 2.3 Update `scripts/install/install-addin.sh` and `scripts/install/install-addin.ps1` to remove any stale `ui-language.js` inside WPS `jsaddons` directories so WPS directory integrity hashes remain stable; verify script syntax (`bash -n`) and existing installer tests pass.

## 3. Microsoft Word & PowerPoint VBA Add-ins

- [x] 3.1 Update `addins/word/build_dotm.py` (`customUI14.xml` with `getLabel`/`getScreentip`/`getSupertip`) and `addins/word/EqnTide.bas` (generated `ChrW$` lookup block, startup-cached `ReadUiLanguage`/`ActiveRibbonLanguage`, `RibbonGetLabel`/`RibbonGetScreentip`/`RibbonGetSupertip`, Win32 `MessageBoxW` Unicode fallback in `NotifyEqnTide`, and localized `StatusBar` progress); rebuild `addins/word/EqnTide.dotm` and update `tests/python/test_word_ribbon.py` to verify dynamic callbacks, startup-only language caching, ASCII cleanliness, and `MessageBoxW` fallback.
- [x] 3.2 Update `addins/powerpoint/build_ppam.py` (`customUI14.xml` with `getLabel`/`getScreentip`/`getSupertip`) and `addins/powerpoint/EqnTide.bas` (generated `ChrW$` lookup block, startup-cached `ReadUiLanguage`/`ActiveRibbonLanguage`, `RibbonGetLabel`/`RibbonGetScreentip`/`RibbonGetSupertip`, and Win32 `MessageBoxW` Unicode fallback in `NotifyEqnTide`); rebuild `addins/powerpoint/EqnTide.ppam` and update `tests/python/test_powerpoint_ribbon.py` to verify dynamic callbacks, startup-only language caching, ASCII cleanliness, and `MessageBoxW` fallback.

## 4. WPS Writer & WPS Presentation JS Add-ins

- [x] 4.1 Update `addins/wps-docs/` (`ribbon.xml`, `index.html`, `main.js`, generated `scripts/i18n.js`, `scripts/ribbon.js`, `scripts/bridge.js`, `scripts/equation_to_latex.js`, `scripts/latex_to_equation.js`) for dynamic Ribbon callbacks (`GetLabel`, `GetScreentip`, `GetSupertip`) loaded once on startup without mid-session `WindowActivate` invalidation, localized offline `alert()` fallback notices, and localized progress taskpane phases; update `tests/wps/test_wps_ribbon.js` and `tests/wps/test_wps_insertion.js` to verify `en`/`vi`/`ru` Ribbon outputs, restart-only language behavior, and offline fallback formatting.
- [x] 4.2 Update `addins/wps-slides/` (`ribbon.xml`, `index.html`, `main.js`, generated `scripts/i18n.js`, `scripts/ribbon.js`, `scripts/bridge.js`) for dynamic Ribbon callbacks (`GetLabel`, `GetScreentip`, `GetSupertip`) loaded once on startup without mid-session `WindowActivate` invalidation, and localized offline `alert()` fallback notices (including `{host}` -> `WPS Slides`); update `tests/wps/test_wps_slides.js` to verify `en`/`vi`/`ru` Ribbon outputs, restart-only language behavior, and offline fallback formatting.

## 5. End-to-End & Pre-Commit Verification

- [x] 5.1 Run full validation across Rust, Python, WPS, and locale drift checks: `python3 scripts/sync_addin_locales.py --check`, `node scripts/checks/check_addin_scripts.js`, `npm test --prefix tests/wps`, `python3 -m unittest discover -s tests/python -p "test_*.py"`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.
- [x] 5.2 Empirically verify WPS Writer/Presentation Ribbon rendering (`getLabel`/`getScreentip`/`getSupertip` and language switching) on local Linux WPS (`/usr/bin/wps`, `/usr/bin/wpp`) and confirm no regressions in desktop online dialogs.
