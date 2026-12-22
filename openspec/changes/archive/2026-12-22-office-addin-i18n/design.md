# Design

## Context

See [proposal.md](./proposal.md) for motivation. Four add-ins ship with EqnTide:
- Microsoft Word global template (`addins/word/EqnTide.bas`, `EqnTideEvents.cls`, `build_dotm.py` -> `EqnTide.dotm`).
- Microsoft PowerPoint macro add-in (`addins/powerpoint/EqnTide.bas`, `EqnTideEvents.cls`, `build_ppam.py` -> `EqnTide.ppam`).
- WPS Writer JS add-in (`addins/wps-docs/ribbon.xml`, `index.html`, `main.js`, `scripts/*.js`).
- WPS Presentation JS add-in (`addins/wps-slides/ribbon.xml`, `index.html`, `main.js`, `scripts/*.js`).

Key technical constraints in the existing codebase:
1. **MS-OVBA ASCII restriction**: `build_dotm.py` and `build_ppam.py` strictly assert `eqntide_src.decode("ascii")` because MS-OVBA source streams use a single-byte MBCS codepage (CP1252). Hand-built MS-CFB RB-trees in both build scripts expect the existing fixed module sets (3 modules in Word, 2 in PowerPoint).
2. **VBA `MsgBox` ANSI limitation**: Built-in VBA `MsgBox` calls ANSI `MessageBoxA` on Windows, turning Vietnamese and Russian Unicode characters into `???` on non-Vietnamese / non-Russian Windows locales (e.g., English CP1252).
3. **Versioned desktop settings**: Persisted desktop settings live in `settings.<release_version>.json` inside `config_dir()`. Scanning and SemVer-sorting filenames from VBA/JS is brittle across upgrades.
4. **Offline execution**: Ribbon controls initialize on host launch (often before EqnTide desktop starts), and fallback dialogs execute specifically when the local bridge is unreachable.

## Goals / Non-Goals

**Goals:**
- Keep `locales/{en,vi,ru}/` as the single source of truth for both online dialogs (`desktop.json`) and add-in Ribbon/status/offline fallback text (`addin.json`).
- Allow all four add-ins to read the active EqnTide desktop language in `<1 ms` with zero network/bridge dependency.
- Render Vietnamese and Russian Unicode cleanly in Ribbon controls, Word `StatusBar`, WPS progress taskpane, and offline fallback alerts on every Windows and Linux locale.
- Keep each Office/WPS session in a single consistent language loaded at add-in startup, so switching language in EqnTide desktop Settings applies cleanly when Office or WPS restarts without mid-session Ribbon invalidation.
- Prevent catalog drift between `locales/` and generated VBA/JS add-in code via automated `--check` verification.

**Non-Goals:**
- Auto-detecting Office/WPS host UI language (`Application.LanguageSettings`) or OS locale; add-ins always follow EqnTide desktop's configured language (`en` default).
- Adding a separate language selector UI inside Office or WPS ribbons.
- Translating developer/diagnostic log lines, internal error strings from the bridge/host, or the brand name `EqnTide`.

## Decisions

### 1. Lightweight offline language indicator (`ui.language` outside WPS `jsaddons`)
- **Decision:** Store the active language strictly inside EqnTide's own per-user local data directory, never inside WPS `jsaddons/` directories.
  - Add `eqntide::config::ui_language_path()` returning `<data_local_dir>/ui.language` (Windows: `%LOCALAPPDATA%\eqntide\EqnTide\data\ui.language`; Linux: `~/.local/share/eqntide/ui.language`; macOS: `~/Library/Application Support/com.eqntide.EqnTide/ui.language`).
  - On desktop startup (after loading/migrating settings) and whenever Settings are persisted via `flush_settings()`, atomically write `<lang>\n` (`en`, `vi`, or `ru`) to `ui.language` when changed. Do **not** write `ui-language.js` inside WPS `jsaddons/` directories, because WPS Office hashes every file inside each add-in directory (`authaddin.json` `md5`) and pops up a new-add-in trust confirmation dialog on restart whenever a file inside `jsaddons/EqnTide*` changes.
  - Add-ins read `ui.language` directly from disk at startup (VBA via `FileSystemObject` on `%LOCALAPPDATA%\eqntide\EqnTide\data\ui.language`; WPS via `wps.FileSystem.ReadFile` across platform candidates matching `getBridgeToken()`). Missing or invalid values default to `"en"`.
- **Alternatives considered:**
  - *Writing `ui-language.js` inside WPS `jsaddons/`:* Rejected because mutating files inside `jsaddons/EqnTide*` changes WPS's directory integrity hash (`md5`) and forces a security confirmation popup every time WPS restarts after a language switch.
  - *Reading `settings.<ver>.json` directly in VBA/JS:* Rejected because versioned filenames require directory scanning, SemVer sorting, and JSON parsing in VBA.
  - *Querying bridge HTTP endpoint:* Rejected because Ribbon load and fallback alerts occur when the bridge is offline.

### 2. Single-source locale catalog (`locales/{en,vi,ru}/addin.json`) + generator (`scripts/sync_addin_locales.py`)
- **Decision:** Store Ribbon labels, screentips, supertips, and status/progress keys in `locales/{en,vi,ru}/addin.json` (with `locales/en/addin.json` canonical). Reuse `addin_dialog.*` from `locales/{en,vi,ru}/desktop.json` without duplicating those strings into `addin.json`.
  - `scripts/sync_addin_locales.py` validates key parity and placeholder parity across `en`/`vi`/`ru`, then:
    1. Updates delimited generated blocks (`' BEGIN GENERATED ADDIN I18N` .. `' END GENERATED ADDIN I18N`) inside `addins/word/EqnTide.bas` and `addins/powerpoint/EqnTide.bas`, encoding every non-ASCII character as pure-ASCII `ChrW$(&HXXXX)` chunks (keeping line lengths safe for VBA's 1023-char logical line and 24-continuation limits).
    2. Writes UTF-8 `addins/wps-docs/scripts/i18n.js` and `addins/wps-slides/scripts/i18n.js` containing the generated dictionary and lookup helpers.
  - Running `scripts/sync_addin_locales.py --check` verifies zero diff and is enforced in `tests/python/`.
- **Alternatives considered:**
  - *Separate `EqnTideI18n.bas` VBA module:* Rejected because both `build_dotm.py` and `build_ppam.py` hand-construct MS-CFB directory RB-trees for fixed module counts; keeping a generated section inside `EqnTide.bas` preserves MS-CFB stability and existing packaging tests.
  - *Hand-maintaining `ChrW$` strings in `.bas`:* Rejected as error-prone and hard to review or extend to new languages.

### 3. Startup-loaded dynamic RibbonX callbacks (applied on host restart)
- **Decision:**
  - In `addins/word/build_dotm.py` and `addins/powerpoint/build_ppam.py` (`customUI14.xml`), keep `<tab id="EqnTideTab" label="EqnTide">` static and switch `<group>` elements to `getLabel="RibbonGetLabel"` and `<button>` elements to `getLabel="RibbonGetLabel" getScreentip="RibbonGetScreentip" getSupertip="RibbonGetSupertip"`.
  - Add `Public Sub RibbonGetLabel / RibbonGetScreentip / RibbonGetSupertip(control As IRibbonControl, ByRef returnedVal)` in `EqnTide.bas`.
  - Cache `m_RibbonLang` once on add-in startup (`RibbonOnLoad` / first `ActiveRibbonLanguage()` call) and reuse that session language across Ribbon callbacks, Word `StatusBar` progress, and offline fallback dialogs without mid-session `WindowActivate` invalidation; changes made in EqnTide Settings take effect on the next Word/PowerPoint launch.
  - In `addins/wps-docs/ribbon.xml` and `addins/wps-slides/ribbon.xml`, keep `<tab id="TabEqnTide" label="EqnTide">` static and use `getLabel="GetLabel"` on groups/buttons and `getScreentip="GetScreentip"` / `getSupertip="GetSupertip"` on buttons, delegating from `main.js` to `scripts/i18n.js`.
  - In WPS `hostOnAddinLoad`, initialize the session language once via `getEqnTideLanguage()` (reading `<data_local_dir>/ui.language` synchronously via `wps.FileSystem.ReadFile`) and do not re-poll or invalidate the Ribbon on `WindowActivate`; changes made in EqnTide Settings apply on the next WPS launch without touching WPS `jsaddons/` directories.
  - Verify WPS `getScreentip`/`getSupertip` behavior empirically on `/usr/bin/wps` and `/usr/bin/wpp` during implementation; if a WPS build ignores `getScreentip`/`getSupertip` on 2006 customUI, adjust cleanly with fallback behavior while preserving `getLabel` localization.
- **Note on existing WPS test:** `tests/wps/test_wps_ribbon.js` previously asserted `toggleLatex.hasAttribute('getLabel') === false` when removing an unrelated dynamic toggle button state; update that test to verify `getLabel="GetLabel"`, `getScreentip`, `getSupertip`, and `en`/`vi`/`ru` callback outputs.

### 4. Unicode-safe offline fallback dialogs (`MessageBoxW` in VBA, UTF-8 `alert()` in WPS)
- **Decision:**
  - In Word and PowerPoint `EqnTide.bas`, declare Win32 `MessageBoxW` and `GetActiveWindow` under `#If Win32 Or Win64 Then` (`#If VBA7 Then Declare PtrSafe ... #Else Declare ... #End If`).
  - In `NotifyEqnTide`, when posting to `/dialog/notify` fails or `allowBridge = False`, use the session language (`ActiveRibbonLanguage()`), resolve the localized message from `code` (falling back to the passed `message` for unknown codes), localize `Found` / `Converted` / `Skipped / Errors` labels, append `detail`, and display via `ShowUnicodeMsgBox(fallbackText, fallbackStyle, "EqnTide")` using `MessageBoxW(GetActiveWindow(), StrPtr(text), StrPtr(title), flags)` (with `MsgBox` fallback only if Win32 call errors or on non-Windows).
  - In WPS Writer and WPS Slides `scripts/bridge.js`, update `formatEqnTideFallbackNotice(options)` to use the session language (`getEqnTideLanguage()`), look up localized message by `options.code` (aware of `SOURCE_APP` variants such as document vs slides and `{host}` substitution for `WPS Slides` / `PowerPoint`), and format localized stat labels before calling `alert()`.

### 5. Harmonized terminology across `en`, `vi`, and `ru`
- Ribbon labels:
  - `en`: `Equations` / `Tools` | `Insert Equation` / `Edit Equation` / `Toggle LaTeX` / `Batch Converter`
  - `vi`: `Công thức` / `Công cụ` | `Chèn công thức` / `Sửa công thức` / `Chuyển đổi LaTeX` / `Chuyển đổi hàng loạt`
  - `ru`: `Формулы` / `Инструменты` | `Вставить формулу` / `Изменить формулу` / `Преобразовать LaTeX` / `Пакетная обработка`
- Align `addin_dialog.*` references in `locales/vi/desktop.json` (`Chuyển đổi LaTeX`, avoiding awkward duplicate wording) and `locales/ru/desktop.json` (`«Преобразовать LaTeX»` / `Преобразование LaTeX`) so online dialogs, offline fallbacks, and Ribbon buttons all use identical action names.

## Risks / Trade-offs

- **[WPS `getScreentip`/`getSupertip` support variance across builds]** -> Verify live on local Linux `/usr/bin/wps` and `/usr/bin/wpp` during implementation and guard `g_ribbonUI.Invalidate` / `InvalidateControl` calls in `try/catch`.
- **[VBA string expression length / continuation limits]** -> Keep generated `ChrW$` expressions split into short helper calls or bounded chunks (`<= 12` continuations per statement) so VBA compiles cleanly on both 32-bit and 64-bit Office.
- **[`ui.language` absent on machines that installed add-ins before opening desktop]** -> All four add-ins gracefully default to `en` whenever `ui.language` is missing; installers remove any legacy `ui-language.js` inside `jsaddons/` so WPS never re-prompts for trust.
