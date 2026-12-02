# Proposal

## Why

The legacy equation upgrade flow in the Microsoft Word VBA template and WPS Writer JS add-in relies on disk-based `.docx` mutation (`POST /convert/document`) and a separate WPS HTML taskpane (`taskpane.html`/`.css`/`.js`). Saving, closing, overwriting on disk, and reopening active documents breaks undo history, fails on unsaved documents, requires fragile Windows file-lock workarounds, and duplicates batch document conversion that already belongs in `eqntide-desktop` Batch Converter and `eqntide-cli`. Removing legacy Upgrade from the Word and WPS Writer add-ins (alongside `POST /convert/document` on the bridge) eliminates fragile file-lock and taskpane code without altering `Toggle LaTeX`, `Insert Equation`, `Edit Equation`, or the Desktop/CLI batch converters.

## What Changes

- **BREAKING**: Remove the HTTP `POST /convert/document` endpoint from the local bridge (`src/bridge/server/`) so the bridge no longer exposes an HTTP route that mutates `.docx` files on disk (returns HTTP `404`). Preserve the underlying Rust library APIs (`eqntide::service::convert_document*`, `ConvertDocumentRequest`, `ConvertDocumentResponse`) so `eqntide-cli` (`--upgrade`, `--to-omml`, default OMML-to-MathType) and `eqntide-desktop` Batch Converter remain unchanged.
- **BREAKING**: Remove legacy Upgrade commands and taskpane files from Microsoft Word and WPS Writer add-ins, leaving both add-ins with the 4 standard Ribbon buttons (`Insert Equation`, `Edit Equation`, `Toggle LaTeX`, `Batch Converter`):
  - Remove `btnUpgradeMathType`, `RibbonUpgradeMathType`, `UpgradeMathTypeMacro`, `UPGRADEMATHTYPEMACRO`, `iconUpgradeMt`, and the `& Upgrade` suffix from `Tools` in `word-template/`.
  - Remove `btnUpgradeLegacy`, `UpgradeLegacyEquations`, `OpenTaskpane`, Windows file-lock pre-close helpers (`isWindowsClient`, `isDocumentOpenInApp`, `reopenDocumentInApp`), the `& Upgrade` suffix on `GroupConvert`, and `wps-addin/taskpane.{html,css,js}` (keeping `wps-addin/toggle-progress.html`).
- Remove the now-unused `arrow-big-up-lines` icon from `RIBBON_ICONS` in `scripts/render_icons.py`, delete its SVG/PNG assets, and update `assets/icons/generated/desktop/manifest.json` so Ribbon assets match the 4 active Ribbon buttons (`pencil-plus`, `edit`, `tex`, `file-type-docx`).
- Leave all other add-in and bridge capabilities (`Insert Equation`, `Edit Equation`, `Toggle LaTeX`, `Batch Converter`, `POST /convert/flat-opc-batch`, `POST /convert/snippets`, `error-report-export`, PowerPoint, and WPS Slides) unchanged.

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `office-addin-batch-reliability`: Remove the disk-based `/convert/document` upgrade and WPS taskpane upgrade requirements.
- `office-addin-icons`: Update Word and WPS Writer Ribbon button inventories from 5 buttons (with `btnUpgradeMathType`/`btnUpgradeLegacy` and WPS taskpane SVGs) to 4 buttons (`btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, `btnBatchConverter`), remove `arrow-big-up-lines`, and remove the WPS taskpane icon requirement.
- `bridge-and-parser-security`: Remove `POST /convert/document` from authenticated active API endpoints and require `POST /convert/document` to return HTTP `404` alongside other removed unsafe/obsolete routes.

## Impact

- **Rust bridge**: `src/bridge/mod.rs`, `src/bridge/server/mod.rs`, `src/bridge/server/convert_routes.rs`, `src/bridge/server/tests.rs`.
- **Microsoft Word template**: `word-template/EqnTide.bas`, `word-template/build_dotm.py`, rebuilt `word-template/EqnTide.dotm`.
- **WPS Writer add-in**: `wps-addin/ribbon.xml`, `wps-addin/main.js`, deleted `wps-addin/taskpane.{html,css,js}`, deleted `wps-addin/assets/icons/arrow-big-up-lines-32.png`.
- **Icons & assets**: `scripts/render_icons.py`, deleted `assets/icons/sources/tabler/arrow-big-up-lines.svg` and `assets/icons/generated/office-ribbon/arrow-big-up-lines-32.png`, updated `assets/icons/generated/desktop/manifest.json`.
- **Tests, CI & docs**: `tests/python/test_word_ribbon.py`, `tests/python/test_icons.py`, `tests/wps/test_wps_ribbon.js`, `tests/wps/test_wps_insertion.js`, `.github/workflows/ci.yml`, `tests/TESTING.md`, `tests/run_all.sh`, `KNOWN_ISSUES.md`, `README.md`, `.agents/skills/eqntide-precommit/SKILL.md`, `.agents/skills/eqntide-release/SKILL.md`.
- **Unchanged**: `eqntide-cli`, `eqntide-desktop` (including Batch Converter), `src/docx/`, `src/service/`, `src/bridge/protocol.rs`, `powerpoint-template/`, `wps-slides-addin/`, and `Toggle LaTeX` / `Insert Equation` / `Edit Equation` behavior.
