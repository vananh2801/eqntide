# Proposal

## Why

There is currently no real-device Apple Silicon tester to verify EqnTide's experimental macOS package (Gatekeeper, Installer, LaunchAgent, URI routing, and WPS Writer/Presentation add-ins), and GitHub Actions' `macos-latest` runner queue occasionally stalls or fails to pick up jobs. Because both `ci.yml` and `build-native.yml` require sequential `macos-latest` runs and `release.yml` hard-requires the fifth `.pkg` asset, macOS runner starvation blocks PR validation and prevents Windows and Linux releases from publishing.

## What Changes

- Remove `macos-latest` from the required `ci.yml` test matrix and `build-native.yml` packaging matrix so PR checks and tagged releases only depend on Windows (`x64`) and Linux (`x64`).
- Revert `release.yml`, `scripts/packaging/check_release.py`, and `tests/python/test_release_validation.py` back to the four official Windows and Linux release assets (`.tar.gz`, `.deb`, `.rpm`, `-setup.exe`) and remove the macOS `(Experimental)` release-asset labeling step.
- Add a standalone manual-only workflow (`.github/workflows/macos-candidate.yml`, triggered solely by `workflow_dispatch`) that runs macOS tests, Clippy, release build, `.pkg` packaging, and smoke install/uninstall on a single `macos-latest` runner and uploads the `.pkg` as a workflow artifact without touching GitHub Releases.
- Preserve all macOS Rust code, packaging scripts (`package_macos.py`, `macos_wps.py`), and cross-platform unit tests (`test_macos_package.py`, `macos_wps`, desktop update selection) so macOS support can be resumed with minimal effort once a tester is available.
- Update `README.md`, `docs/MACOS.md`, and `openspec/changes/restore-macos-arm64-support/tasks.md` to document that macOS binary release distribution is paused pending real-device testing.

## Capabilities

### New Capabilities

### Modified Capabilities

- `release-packaging`: Add a manual-only macOS candidate workflow requirement that remains decoupled from required PR CI and the four-asset Windows/Linux release pipeline.

## Impact

- Affected workflows: `.github/workflows/ci.yml`, `.github/workflows/build-native.yml`, `.github/workflows/release.yml`, and new `.github/workflows/macos-candidate.yml`.
- Affected scripts/tests: `scripts/packaging/check_release.py`, `tests/python/test_release_validation.py` (with `tests/python/test_workflow_security.py` automatically verifying SHA pinning across all workflows).
- Affected docs/tracking: `README.md`, `docs/MACOS.md`, and `openspec/changes/restore-macos-arm64-support/tasks.md`.
- No Rust runtime, bridge protocol, document codec, or Windows/Linux packaging behavior changes.
