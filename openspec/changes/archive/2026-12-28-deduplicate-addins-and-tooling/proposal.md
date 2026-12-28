# Proposal

## Why

The four Office add-ins and their build/install scripts contain heavy copy-paste duplication: `addins/wps-docs/` and `addins/wps-slides/` duplicate ~900+ lines of ES5 JS (including 4 copies of platform data-directory resolution) plus 6 icon PNGs and `ribbon.xml`; `addins/word/EqnTide.bas` (4,897L) and `addins/powerpoint/EqnTide.bas` (3,997L) duplicate ~1,400+ lines of VBA (JSON parser, bridge client, protocol parsers) while `build_dotm.py` and `build_ppam.py` still share ~51% copy-pasted OLE2/Ribbon packaging code; `sync_addin_locales.py` leaks slide-only dialog text into Writer/Word and uses a different locale-code rule than `apps/desktop/build.rs`; and `scripts/{install,packaging}/` repeat release-tag resolution, layout detection, and PowerShell registry helpers across multiple scripts.

## What Changes

- Introduce shared add-in authoring sources under `addins/shared/` (shared WPS JS modules + icons and shared VBA core modules/sections) with deterministic sync/build generation and CI `--check` verification, keeping each deployed WPS folder self-contained at runtime and preserving the single-module VBA `.bas` topology required by `CODING_CONVENTIONS.md`.
- Extract the remaining duplicated OLE2/FAT/CustomUI14/round-trip verification logic from `addins/word/build_dotm.py` and `addins/powerpoint/build_ppam.py` into `addins/shared/`.
- Filter `DIALOG_CODES` per host in `scripts/sync_addin_locales.py` so Writer/Word omit slide-only messages and Presentation omits document-only messages, align locale-code validation rules between `apps/desktop/build.rs` and `sync_addin_locales.py`, and run `sync_addin_locales.py --check` explicitly in CI.
- Deduplicate helper logic in `scripts/packaging/` (centralize exact-tag resolution in `workspace_version.py`) and `scripts/install/` (extract shared PowerShell install/registry/layout helper module for Windows scripts).
- Keep macOS-specific WPS fixes (`callbacks.js`, `server/auth.rs` macOS paths, `check_release.py` `.pkg` validation) inside `restore-macos-arm64-support` so this change does not collide with active macOS work.

## Capabilities

### New Capabilities
<!-- None; refactors add-in and tooling layout while tightening host-scoped i18n parity. -->

### Modified Capabilities
- `office-addin-i18n`: Scope generated add-in dialog tables strictly to messages valid for each host (Writer/Word vs Slides/PowerPoint) and align locale-code validation across desktop and add-in tooling.

## Impact

- Affects `addins/{shared,wps-docs,wps-slides,word,powerpoint}/`, `scripts/sync_addin_locales.py`, `scripts/checks/`, `scripts/install/`, `scripts/packaging/`, `apps/desktop/build.rs`, and `.github/workflows/ci.yml`.
- Independent of Rust core/desktop Waves 1–2; coordinate with `restore-macos-arm64-support` on `scripts/packaging/macos_wps.py` and `check_release.py`.
- Detailed `specs/`, `design.md`, and `tasks.md` will be authored when starting Wave 3.
