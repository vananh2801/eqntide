# Proposal

## Why

EqnTide has no macOS hardware available for real-device testing, so maintaining unverified macOS packaging, AppKit URL bridging, LaunchAgent lifecycle hooks, WPS add-in integration, and Apple target audits adds ongoing maintenance burden and dead code. Dropping macOS support completely keeps the repository focused exclusively on verified Windows (`x64`) and Linux (`x64`) targets.

## What Changes

- **BREAKING**: Remove all macOS-specific workflows, packaging scripts, install/uninstall scripts, verification checks, documentation, and test suites (`.github/workflows/macos-candidate.yml`, `scripts/packaging/package_macos.py`, `scripts/packaging/macos_wps.py`, `scripts/packaging/macos-scripts/`, `scripts/packaging/macos-wps/`, `scripts/install/uninstall-macos.sh`, `scripts/checks/check_macos_install.py`, `scripts/checks/probe_macos_wps.sh`, `tests/python/test_macos_package.py`, `tests/wps/test_macos_payload.js`, `docs/MACOS.md`).
- **BREAKING**: Remove all macOS Rust code, Objective-C build integration, and macOS-only dependencies (`apps/desktop/macos_url.m`, `apps/desktop/build.rs` clang/AppKit step, `crates/eqntide-bridge/src/macos_wps/`, `roxmltree` macOS target dependency, `.app` bundle lookup paths, CLI `--wps` mode, `InstallMode::MacOsPkg` and Installer handoff, `Event::WpsNotice`, `lsof` owner probe, macOS socket/folder/event-loop/shortcut `cfg` branches, and `Cmd+` shortcut alias handling).
- Remove the 6 macOS-only desktop locale keys across `locales/{en,vi,ru}/desktop.json`.
- Remove macOS bridge token discovery (`~/Library/Application Support/com.eqntide.EqnTide/`) and `/usr/bin/open` URI cold-start branches from WPS JavaScript add-ins (`addins/shared/wps/`, `addins/wps-docs/`, `addins/wps-slides/`) and their tests.
- Remove `x86_64-apple-darwin` and `aarch64-apple-darwin` from `deny.toml`, reject macOS targets cleanly in `scripts/packaging/package_native.py` and `scripts/install/install-addin.sh`, and update `README.md` and `.agents/skills/eqntide-release/SKILL.md` to declare Windows (`x64`) and Linux (`x64`) as the sole supported platforms.
- Remove the abandoned in-progress OpenSpec change `openspec/changes/restore-macos-arm64-support/`.

## Capabilities

### New Capabilities

### Modified Capabilities

- `release-packaging`: Remove the manual-only macOS candidate workflow requirement and scope CI, packaging, and release pipelines exclusively to Windows (`x64`) and Linux (`x64`).
- `desktop-update-check`: Remove macOS `.pkg` installer selection and **Download & Open Installer** handoff from update download and prerelease metadata requirements.
- `office-addin-batch-reliability`: Remove the macOS bridge token discovery and `/usr/bin/open` cold-start requirement from WPS JavaScript add-ins.
- `workspace-dependency-policy`: Restrict `cargo-deny` audit targets and platform boundary checks to Linux (`x86_64-unknown-linux-gnu`) and Windows (`x86_64-pc-windows-msvc`).
- `desktop-canvas-editing`: Scope the system clipboard backend scenario to Linux (Wayland/X11) and Windows without macOS.
- `desktop-custom-shortcuts`: Remove macOS `Cmd+D` notation from the fixed system pin shortcut requirement.
- `desktop-pinned-formulas`: Remove macOS `Cmd+D` notation from the canvas selection pinning requirement.
- `docx-smart-conversion`: Scope CLI `--version` full release version reporting to Linux and Windows.
- `office-equation-double-click`: Scope non-Windows `GET /host/capabilities` reporting to Linux without macOS.

## Impact

- Affected crates & binaries: `apps/desktop/`, `apps/cli/`, `crates/eqntide-bridge/`, `locales/{en,vi,ru}/desktop.json`.
- Affected add-ins & tooling: `addins/{shared/wps,wps-docs,wps-slides}/`, `.github/workflows/`, `scripts/{packaging,install,checks}/`, `tests/{python,wps}/`, `deny.toml`, `docs/`, `README.md`, `.agents/skills/eqntide-release/SKILL.md`.
- Affected OpenSpec artifacts: Removes `openspec/changes/restore-macos-arm64-support/` and updates 9 capability specifications to reflect Windows (`x64`) and Linux (`x64`) only.
- Windows (`x64`) and Linux (`x64`) runtime behavior, bridge protocol, document conversion, and four-asset release outputs remain unchanged.
