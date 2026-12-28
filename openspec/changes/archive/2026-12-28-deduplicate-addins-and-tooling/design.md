# Design

## Context

See `proposal.md` for motivation. `CODING_CONVENTIONS.md` requires WPS add-in folders (`addins/wps-docs/`, `addins/wps-slides/`) to remain directly loadable as ordinary scripts by WPS hosts and preserves the single-module VBA `.bas` topology for Word (`addins/word/EqnTide.bas`) and PowerPoint (`addins/powerpoint/EqnTide.bas`). Meanwhile, ~900+ lines of ES5 JS, 6 PNG icons, `main.js`, `ribbon.xml`, ~1,400+ lines of VBA, ~51% of `build_dotm.py`/`build_ppam.py`, and helper routines in `scripts/{install,packaging}/` are copy-pasted across files.

## Goals / Non-Goals

**Goals:**
- Author shared WPS JS logic (bridge client, session/action guard, LaTeX helper, data-directory path resolver, `main.js`, `ribbon.xml`, and shared Ribbon icon PNGs) once under `addins/shared/wps/`, and deterministically sync/verify them into `addins/wps-docs/` and `addins/wps-slides/` so both runtime folders remain 100% self-contained.
- Author shared VBA core procedures (JSON parser/serializer, bridge HTTP client, batch protocol parser, common helpers) once under `addins/shared/vba/` and deterministically splice them between explicit `' BEGIN/END GENERATED SHARED VBA` markers in `addins/word/EqnTide.bas` and `addins/powerpoint/EqnTide.bas` (preserving single-module `.bas` topology and ASCII-only invariants) with `--check` drift verification.
- Extract the remaining duplicated OLE2/FAT/CustomUI14/round-trip verification logic from `addins/word/build_dotm.py` and `addins/powerpoint/build_ppam.py` into `addins/shared/`.
- Scope `DIALOG_CODES` per host in `scripts/sync_addin_locales.py`, wire explicit `--check` verification in `.github/workflows/ci.yml`, centralize exact release-tag resolution in `scripts/packaging/workspace_version.py`, and extract a shared PowerShell helper script for `scripts/install/*.ps1`.

**Non-Goals:**
- Modifying `scripts/packaging/macos-wps/callbacks.js`, `scripts/packaging/macos_wps.py`, `scripts/packaging/check_release.py` macOS `.pkg` asset lists, or `crates/eqntide-bridge/src/server/auth.rs` (owned by `restore-macos-arm64-support`).
- Modifying `apps/desktop/build.rs` (owned by `refactor-desktop-app-state-and-shell` so Waves 2 and 3 have zero file overlap; locale-code validation alignment in `apps/desktop/build.rs` is tracked there).

## Decisions

### 1. Shared WPS authoring source + deterministic sync script (`scripts/sync_addin_shared.py`)
- Store canonical shared WPS JS modules (e.g., `addins/shared/wps/paths.js` for the 4x-duplicated data-dir probing, shared bridge/actions/latex helpers, `main.js`, `ribbon.xml`, and `assets/` icons) under `addins/shared/wps/`.
- Sync deterministic copies into `addins/wps-docs/` and `addins/wps-slides/` (keeping host-specific files like `document.js`, `extraction.js`, `editing.js`, `conversion.js`, and host hooks separate) and provide `python3 scripts/sync_addin_shared.py --check` so CI catches any manual drift immediately.
- Keeps runtime folders completely self-contained for WPS `jsaddons` loading and preserves `EqnTideModules` load-order verification.

*Alternative considered:* Loading relative `../shared/` paths at runtime from `index.html`. Rejected because WPS installs `wps-docs` and `wps-slides` as independent add-in directories without a shared parent directory.

### 2. Shared VBA core spliced into single-module `.bas` + shared OLE2 builder helpers
- Place the ~35 byte-identical VBA procedures (JSON parser/serializer, protocol parsers, shared bridge/ribbon utilities) in `addins/shared/vba/core.bas` and splice them cleanly between `' BEGIN/END GENERATED SHARED VBA` markers in `addins/word/EqnTide.bas` and `addins/powerpoint/EqnTide.bas` via `scripts/sync_addin_shared.py` (mirroring the existing `' BEGIN/END GENERATED ADDIN I18N` pattern from `sync_addin_locales.py`).
- Extract shared `build_vba_ole2`, `RIBBON_IMAGES`, `customui14_xml`, `customui_rels`, TypeLib reference helpers, ASCII/CRLF validation, and `olefile`/`oletools` round-trip verification from `build_dotm.py` and `build_ppam.py` into `addins/shared/` (e.g., `addins/shared/vba_ole2.py` and `addins/shared/customui.py`), then rebuild `EqnTide.dotm` and `EqnTide.ppam` and verify with `tests/python/`.

### 3. Host-scoped `DIALOG_CODES` & deduplicated packaging/install helpers
- Partition `DIALOG_CODES` in `scripts/sync_addin_locales.py` into `COMMON_DIALOG_CODES`, `DOCUMENT_DIALOG_CODES` (`dialog.no_active_document`), and `SLIDES_DIALOG_CODES` (`dialog.no_active_slide`, `dialog.omml_unsupported_in_slides`) so each host receives only valid messages.
- Centralize exact-tag resolution (`EQNTIDE_BUILD_TAG` -> `GITHUB_REF_NAME` -> `git describe --tags --exact-match HEAD`) in `scripts/packaging/workspace_version.py` and import it from `package_native.py`, `build_linux_portable.py`, and `check_release.py` (without changing `check_release.py`'s expected asset list owned by `restore-macos-arm64-support`).
- Extract duplicated Windows PowerShell helpers (`Get-HklmValue`, `Test-AllUserInstall`, `Test-UnderProgramFiles`, layout detection) into `scripts/install/common.ps1` dot-sourced by `install-session-addins.ps1`, `install-bridge-startup.ps1`, and `register-uri.ps1` (ensuring packaging scripts copy `common.ps1` alongside installed `.ps1` scripts).

## Risks / Trade-offs

- [Rebuilding `.dotm`/`.ppam` binaries requires `olefile`/`oletools` in Python] -> Check installed Python packages; keep `addins/shared/requirements.txt` and `tests/python/test_*` verifying round-trip structure and VBA source parity.
- [Dot-sourcing `common.ps1` in installed Windows layouts could fail if `package_native.py` or `installer.nsi` omits `common.ps1`] -> Update `package_native.py` and `installer.nsi` (plus `test_windows_dev_scripts.py` / packaging tests) together so `common.ps1` is always staged next to the `.ps1` scripts.
