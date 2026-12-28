# office-addin-i18n Specification

## Purpose

Provides single-source-of-truth three-language (`en`, `vi`, `ru`) localization across all four Office and WPS add-ins (Word VBA, PowerPoint VBA, WPS Writer JS, and WPS Presentation JS) synchronized with the saved EqnTide desktop language for both online and offline use.

## Requirements

### Requirement: Single-source add-in localization catalog and drift verification
All Ribbon group labels, button labels, screentips, supertips, status/progress text, and offline fallback alert strings for Word, PowerPoint, WPS Writer, and WPS Presentation SHALL originate from `locales/{en,vi,ru}/` (`addin.json` and `desktop.json` `addin_dialog.*`) and compile deterministically into the four add-ins with automated drift verification.

#### Scenario: Editing a locale catalog and running synchronization updates all four add-ins
- **WHEN** a developer updates a localized string in `locales/{en,vi,ru}/addin.json` or `locales/{en,vi,ru}/desktop.json` (`addin_dialog.*`) and runs the add-in locale sync script
- **THEN** the generated pure-ASCII VBA lookup tables in `addins/word/EqnTide.bas` and `addins/powerpoint/EqnTide.bas` and the UTF-8 catalogs in `addins/wps-docs/scripts/i18n.js` and `addins/wps-slides/scripts/i18n.js` update deterministically

#### Scenario: Stale generated add-in locale tables fail automated verification
- **WHEN** a locale JSON entry diverges from the generated VBA or WPS add-in localization tables
- **THEN** the verification check fails and identifies the out-of-sync add-in target

#### Scenario: VBA modules remain strictly ASCII-only after localization generation
- **WHEN** Vietnamese and Russian translations are generated into `addins/word/EqnTide.bas` and `addins/powerpoint/EqnTide.bas`
- **THEN** every non-ASCII code point is encoded via ASCII VBA `ChrW$` expressions so `build_dotm.py` and `build_ppam.py` ASCII validation succeeds without mojibake

### Requirement: Offline desktop language synchronization for all add-ins
EqnTide desktop startup and settings persistence SHALL atomically write the active language code (`en`, `vi`, or `ru`) to `<data_local_dir>/ui.language` without modifying installed WPS `jsaddons` directories so all four add-ins read the saved desktop language offline without invalidating WPS add-in integrity hashes, defaulting to `en` when absent or invalid.

#### Scenario: Desktop language change persists offline indicator without mutating WPS add-in directories
- **WHEN** the user selects `Tiếng Việt` (`vi`) or `Русский` (`ru`) in EqnTide desktop Settings
- **THEN** `<data_local_dir>/ui.language` is updated atomically with the new language code alongside settings persistence
- **AND** installed WPS `jsaddons` directories are left untouched so WPS Office does not re-prompt to confirm a new or modified add-in on restart

#### Scenario: Fresh install without language indicator defaults cleanly to English
- **WHEN** an Office or WPS add-in loads before `ui.language` exists or encounters an unrecognized language code
- **THEN** the add-in resolves its active language to `en` without error

### Requirement: Dynamic Ribbon labels and tooltips loaded on host startup across all four add-ins
Word (`customUI14.xml`), PowerPoint (`customUI14.xml`), WPS Writer (`ribbon.xml`), and WPS Presentation (`ribbon.xml`) SHALL preserve the brand tab label `EqnTide` and supply dynamic Ribbon group labels, button labels, screentips, and supertips in `en`, `vi`, or `ru` resolved at add-in startup, keeping the active host session consistent until the host application restarts.

#### Scenario: Ribbon displays localized labels and tooltips matching saved desktop language
- **WHEN** Word, PowerPoint, WPS Writer, or WPS Presentation opens while the saved desktop language is Vietnamese or Russian
- **THEN** the `EqnTide` Ribbon groups (`Công thức` / `Công cụ`, `Формулы` / `Инструменты`) and buttons (`Chèn công thức`, `Sửa công thức`, `Chuyển đổi LaTeX`, `Chuyển đổi hàng loạt`; `Вставить формулу`, `Изменить формулу`, `Преобразовать LaTeX`, `Пакетная обработка`) plus their screentips and supertips display in that language

#### Scenario: Switching language in desktop Settings applies after restarting the host application
- **WHEN** the user switches language in EqnTide desktop Settings while Word, PowerPoint, WPS Writer, or WPS Presentation is already open
- **THEN** the open host session retains its startup Ribbon and offline fallback language without mid-session invalidation, and displays the newly selected language on the next restart of the host application

### Requirement: Localized status and progress indicators in add-ins
Word `StatusBar` progress messages and WPS Writer progress taskpane phase labels SHALL display in the active host session language loaded at add-in startup (`en`, `vi`, or `ru`).

#### Scenario: Batch conversion progress text renders in active desktop language
- **WHEN** a multi-formula Toggle LaTeX operation runs in Word or WPS Writer while the saved desktop language is Vietnamese or Russian
- **THEN** Word's `StatusBar` (`EqnTide: Đang chuyển đổi công thức (x / y)...` / `EqnTide: Преобразование формул (x / y)...`, `EqnTide: Đang quét công thức (x)...` / `EqnTide: Поиск формул (x)...`) and WPS Writer's progress pane (`Đang chuyển sang LaTeX` / `Đang chèn công thức`, `Замена на LaTeX` / `Вставка формул`) display in that language

### Requirement: Host-scoped add-in dialog localization and consistent locale code validation
Add-in localization generation SHALL emit only dialog messages applicable to each host (omitting slide-only messages such as `dialog.no_active_slide` and `dialog.omml_unsupported_in_slides` from Word and WPS Writer, and omitting document-only messages such as `dialog.no_active_document` from PowerPoint and WPS Presentation), and CI SHALL explicitly run add-in locale and shared-source drift checks.

#### Scenario: Writer and Word add-ins exclude slide-only dialog entries
- **WHEN** `sync_addin_locales.py` generates localization tables for `word`, `wps-docs`, `powerpoint`, and `wps-slides`
- **THEN** `word` and `wps-docs` exclude `dialog.no_active_slide` and `dialog.omml_unsupported_in_slides`, while `powerpoint` and `wps-slides` exclude `dialog.no_active_document`

#### Scenario: Shared WPS and VBA add-in sources stay synchronized under CI drift checks
- **WHEN** shared WPS JavaScript modules, shared Ribbon icons, or shared VBA helpers under `addins/shared/` diverge from the checked-in add-in files
- **THEN** the automated drift verification script fails and identifies the out-of-sync add-in target
