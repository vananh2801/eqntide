# Tasks

## 1. Shared WPS & VBA Add-In Sources + Drift Check

- [x] 1.1 Create `addins/shared/wps/` containing shared WPS JS modules (including unified platform data-directory path resolution used by both `bridge.js` and `i18n.js`, plus shared bridge/actions/latex helpers, `main.js`, `ribbon.xml`, and shared Ribbon icon PNGs) and `scripts/sync_addin_shared.py` (`--check` and sync modes) to keep `addins/wps-docs/` and `addins/wps-slides/` deterministically synchronized while self-contained at runtime; verify with `python3 scripts/sync_addin_shared.py --check`, `node scripts/checks/check_addin_scripts.js`, and `npm test --prefix tests/wps`.
- [x] 1.2 Extract the byte-identical VBA core procedures (JSON parser/serializer, bridge HTTP helpers, protocol parsers, shared Ribbon utilities) into `addins/shared/vba/core.bas` spliced between `' BEGIN/END GENERATED SHARED VBA` markers in `addins/word/EqnTide.bas` and `addins/powerpoint/EqnTide.bas` via `scripts/sync_addin_shared.py`; verify ASCII-only invariants and `--check` drift detection.
- [x] 1.3 Extract the duplicated OLE2/FAT/CustomUI14/round-trip verification builders from `addins/word/build_dotm.py` and `addins/powerpoint/build_ppam.py` into `addins/shared/`, rebuild `EqnTide.dotm` and `EqnTide.ppam`, and verify with `python3 -m unittest discover -s tests/python -p "test_*.py"`.

## 2. Host-Scoped Add-In Locales & CI Drift Enforcement

- [x] 2.1 Filter `DIALOG_CODES` per host in `scripts/sync_addin_locales.py` (excluding slide-only keys from Word/WPS Writer and document-only keys from PowerPoint/WPS Presentation), regenerate add-in locale tables + `.dotm`/`.ppam`, update `tests/python/test_addin_locales.py`, and add explicit `sync_addin_locales.py --check` and `sync_addin_shared.py --check` steps to `.github/workflows/ci.yml`; verify with Python and WPS tests.

## 3. Deduplicate Packaging & Install Script Helpers

- [x] 3.1 Centralize exact release-tag resolution (`EQNTIDE_BUILD_TAG` -> `GITHUB_REF_NAME` -> `git describe --tags --exact-match HEAD`) in `scripts/packaging/workspace_version.py` and switch `scripts/packaging/package_native.py`, `scripts/packaging/build_linux_portable.py`, and `scripts/packaging/check_release.py` to call it (without changing `check_release.py` asset expectations); verify with `python3 -m py_compile` and `python3 -m unittest discover -s tests/python -p "test_*.py"`.
- [x] 3.2 Extract duplicated Windows PowerShell helpers (`Get-HklmValue`, `Test-AllUserInstall`, `Test-UnderProgramFiles`, layout detection) into `scripts/install/common.ps1` dot-sourced by `install-session-addins.ps1`, `install-bridge-startup.ps1`, and `register-uri.ps1`, ensure `package_native.py` and `installer.nsi` stage `common.ps1` alongside `.ps1` scripts, and verify with `tests/python/test_windows_dev_scripts.py` and packaging tests.

## 4. Verification

- [x] 4.1 Run all applicable add-in, Python, YAML, and workspace verification checks (`python3 scripts/sync_addin_locales.py --check`, `python3 scripts/sync_addin_shared.py --check`, `node scripts/checks/check_addin_scripts.js`, `npm test --prefix tests/wps`, `python3 -m unittest discover -s tests/python -p "test_*.py"`).
