# Design

## Context

See `proposal.md` for motivation. Both the Microsoft Word VBA template (`word-template/EqnTide.bas`, `word-template/build_dotm.py`) and the WPS Writer JS add-in (`wps-addin/main.js`, `wps-addin/ribbon.xml`) expose `Insert Equation`, `Edit Equation`, `Toggle LaTeX`, and `Batch Converter`, while also carrying a legacy disk-based `Upgrade MathType` command that closes/reopens `.docx` files and calls `POST /convert/document` (plus a 35 KB `wps-addin/taskpane.{html,css,js}` webview in WPS Writer). Meanwhile, `eqntide-desktop` Batch Converter and `eqntide-cli` call `eqntide::service::convert_document*` directly in Rust and do not use the HTTP route.

## Goals / Non-Goals

**Goals:**
- Remove legacy Upgrade commands, Windows file-lock close/reopen helpers, and WPS upgrade taskpane assets from Microsoft Word and WPS Writer add-ins without modifying any other add-in feature.
- Eliminate the obsolete `POST /convert/document` HTTP route on the local bridge (`404`) while keeping Rust library document conversion (`eqntide::service::convert_document*`) intact for `eqntide-cli` and `eqntide-desktop` Batch Converter.
- Standardize Word and WPS Writer Ribbons to the same 4-button layout (`Insert Equation`, `Edit Equation`, `Toggle LaTeX`, `Batch Converter`) and clean up the unused `arrow-big-up-lines` icon asset.

**Non-Goals:**
- Adding replacement in-place `To MathType` or `To OMML` commands to the add-ins.
- Changing `Toggle LaTeX`, `Insert Equation`, `Edit Equation`, `POST /convert/flat-opc-batch`, `POST /convert/snippets`, or `error-report-export`.
- Changing `eqntide-cli` (`--upgrade`, `--to-omml`, default) or `eqntide-desktop` Batch Converter (`desktop/src/batch.rs`).
- Changing PowerPoint (`powerpoint-template/`) or WPS Slides (`wps-slides-addin/`).

## Decisions

### 1. Remove `POST /convert/document` HTTP route while preserving Rust service APIs
- **Choice:** Delete the `(Method::Post, "/convert/document")` match arm in `src/bridge/server/mod.rs` and `handle_document_conversion` (plus `is_upgrade_target` and `document_report_meta`) in `src/bridge/server/convert_routes.rs`. Keep `ConvertDocumentRequest`, `ConvertDocumentResponse`, and `eqntide::service::convert_document*` untouched.
- **Rationale:** With Word and WPS no longer offering disk-based document upgrade, no HTTP client calls `/convert/document`. Returning `404` reduces the bridge's filesystem mutation surface (mirroring `/open/folder`) without touching `eqntide-cli` or `eqntide-desktop`.

### 2. Remove Upgrade commands and WPS taskpane cleanly with zero spillover
- **Choice:**
  - Word (`word-template/`): delete `btnUpgradeMathType`, `iconUpgradeMt`, `UPGRADEMATHTYPEMACRO`, `RibbonUpgradeMathType`, and `UpgradeMathTypeMacro`, rename `Tools &amp; Upgrade` to `Tools`, and rebuild `word-template/EqnTide.dotm`.
  - WPS Writer (`wps-addin/`): delete `taskpane.html`, `taskpane.css`, and `taskpane.js`, remove `btnUpgradeLegacy`, `UpgradeLegacyEquations`, `OpenTaskpane`, `isWindowsClient`, `isDocumentOpenInApp`, and `reopenDocumentInApp`, rename `Tools &amp; Upgrade` to `Tools`, and trim the disk-upgrade phrase from `btnBatchConverter`'s `supertip`.
  - Icons (`scripts/render_icons.py`): remove `"arrow-big-up-lines"` from `RIBBON_ICONS` and delete its unused SVG/PNG assets, leaving the 4 shared Ribbon icons (`pencil-plus`, `edit`, `tex`, `file-type-docx`).
- **Rationale:** Keeps every remaining macro/JS helper (`ToggleLatex`, `EditEquation`, `InsertEquation`, `CompactFlatOpc`, `InsertFlatOpcInline`, `InsertOmmlToSelection`) completely untouched and matches the existing 4-button Ribbon layout on PowerPoint and WPS Slides.

## Risks / Trade-offs

- **Breaking change for outdated installed add-ins** -> Any user running an older `EqnTide.dotm` or older `wps-addin` against the updated bridge will receive HTTP `404` on `/convert/document`. Mitigation: installers and `install-addin` scripts replace `EqnTide.dotm` and `wps-addin/` atomically.
- **Users needing bulk `.docx` conversion or legacy Equation 3.0 upgrade** -> Mitigation: the `Batch Converter` button (`btnBatchConverter`) remains in the `Tools` Ribbon group and launches `eqntide-desktop` Batch Converter (`eqntide://open?tab=batch`), where bulk conversion and `--upgrade` remain fully supported.
