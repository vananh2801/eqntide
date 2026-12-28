# Design

## Context

See `proposal.md` for motivation. Previously, `2026-12-22-pause-macos-ci-and-release` removed `macos-latest` from required CI and release workflows while intentionally retaining the manual `.github/workflows/macos-candidate.yml` workflow, macOS packaging/install scripts, Objective-C URL bridge, `eqntide-bridge::macos_wps` module, `InstallMode::MacOsPkg` updater flow, macOS WPS add-in paths, `deny.toml` Darwin targets, and the in-progress `openspec/changes/restore-macos-arm64-support/` change.

With the decision to drop macOS support completely, every macOS-only artifact and conditional branch across Rust crates, WPS JavaScript add-ins, packaging/install tooling, locales, tests, documentation, and OpenSpec specs should be removed cleanly without regressing Windows (`x64`) or Linux (`x64`).

## Goals / Non-Goals

**Goals:**
- Delete all macOS-only files, workflows, packaging/check scripts, documentation, tests, and the abandoned `openspec/changes/restore-macos-arm64-support/` change.
- Remove every `target_os = "macos"` branch, `MacOsPkg` updater mode, `macos_wps` bridge module, Objective-C build hook, macOS `.app` path lookup, `Cmd+` shortcut alias/handling, and the 6 macOS-only locale keys (`en`, `vi`, `ru`).
- Remove macOS path discovery and `/usr/bin/open` cold-start logic from WPS JavaScript add-ins (`addins/shared/wps/`, `addins/wps-docs/`, `addins/wps-slides/`) while keeping shared/host add-in copies synchronized.
- Limit `deny.toml`, `package_native.py`, and `install-addin.sh` strictly to Windows (`x64`) and Linux (`x64`), rejecting `*-apple-darwin` targets before staging.
- Keep `Cargo.lock` minimal and clean after dropping the macOS target dependency `roxmltree` from `crates/eqntide-bridge/Cargo.toml` (`roxmltree` remains in `[dev-dependencies]`).

**Non-Goals:**
- Changing any Windows (`x64`) or Linux (`x64`) runtime behavior, installer logic, bridge protocol, or four-asset release output.
- Removing generic Unix helpers shared with Linux (such as `eqntide::config::effective_uid`, `ensure_private_dir_with_owner`, Unix domain socket IPC in `apps/desktop/src/instance.rs`, or `#[cfg(unix)]` code paths used on Linux).
- Modifying historical archived OpenSpec changes under `openspec/changes/archive/` or historical `CHANGELOG.md` entries.

## Decisions

### 1. Thorough removal of macOS branches vs. retaining passive aliases
- **Decision:** Remove all `cfg(target_os = "macos")` branches, `InstallMode::MacOsPkg`, `Cmd+` alias parsing in `apps/desktop/src/shortcuts.rs`, and macOS `navigator.platform` checks in WPS JS add-ins.
- **Rationale:** Keeping dead `Cmd+` or Darwin branches without any macOS build/test coverage creates silent bit-rot and diverges from the explicit Windows+Linux-only contract.
- **Alternative considered:** Keeping `Cmd+` parsing in `ShortcutChord::parse` as a harmless alias. Rejected per explicit requirement for thorough cleanup; canonical serialized shortcuts already always emit `Ctrl+...` via `to_canonical_string()`.

### 2. Preserve shared Unix/Linux abstractions while simplifying OS guards
- **Decision:** Keep Linux-used `cfg(unix)` and `effective_uid` utilities intact, while simplifying macOS-excluding guards:
  - `apps/desktop/src/runtime.rs`: `open_folder` becomes `#[cfg(target_os = "windows")]` (`explorer`) and `#[cfg(not(target_os = "windows"))]` (`xdg-open`), and `healthy()` drops the macOS `/usr/sbin/lsof` block.
  - `apps/desktop/src/instance.rs`: drop the macOS `/tmp` fallback workaround (`#[cfg(target_os = "macos")]`) and always use `std::env::temp_dir()` for the Unix socket fallback path on Linux.
  - `apps/desktop/src/wgpu_runner/event_loop.rs`: drop the `#[cfg(not(target_os = "macos"))]` guard so `WindowEvent::Moved(_)` always returns early on Windows/X11/Wayland.
  - `apps/desktop/src/app/keyboard/mod.rs` and `apps/desktop/src/app/completion/keys.rs`: simplify `modifiers.ctrl || (!cfg!(target_os = "macos") && modifiers.command)` to `modifiers.ctrl || modifiers.command` (or `modifiers.ctrl`).
  - `apps/cli/src/cli/mod.rs`: simplify `input` clap attribute back to `#[arg(required_unless_present = "server")]` and remove the `--wps` flag, `WpsAction`, and `/Applications/EqnTide.app` startup helpers.
- **Rationale:** Minimizes `#[cfg]` noise while preserving exact Linux and Windows behavior.

### 3. Synchronize WPS shared and per-host add-in scripts
- **Decision:** Edit `addins/shared/wps/scripts/{data_paths.js, bridge.js}` and mirror the exact edits into `addins/wps-docs/scripts/` and `addins/wps-slides/scripts/` (verifying via `tests/python/test_addin_shared.py`).
- **Rationale:** `test_addin_shared.py` enforces byte-identical parity between `addins/shared/wps/` and both WPS host directories; updating all three prevents sync-test failures.

### 4. Reject macOS targets explicitly in packaging and install scripts
- **Decision:** In `scripts/packaging/package_native.py`, remove `package_macos` import/dispatch and reject any unsupported target (including `*-apple-darwin`) via `parser.error(...)` before staging. In `scripts/install/install-addin.sh`, drop the `Darwin*)` branch so macOS falls into the existing unsupported-OS error case.
- **Rationale:** Clear, fail-fast behavior with existing integration tests updated to assert unsupported target rejection.

### 5. Retire `openspec/changes/restore-macos-arm64-support/`
- **Decision:** Delete `openspec/changes/restore-macos-arm64-support/` completely as part of implementing `drop-macos-support` rather than archiving it.
- **Rationale:** Archiving an uncompleted opposite-direction change would pollute the archive with never-shipped macOS specs (`macos-session-integration`); git history preserves it if ever revisited.

## Risks / Trade-offs

- **Broken i18n catalog parity** -> `apps/desktop/build.rs` validates all locales against `locales/en/desktop.json` at compile time. Removing all 6 macOS keys simultaneously from `en`, `vi`, and `ru` keeps `cargo test` and `build.rs` clean.
- **Hidden test references to `MacOsPkg`, `macos_wps`, or `Cmd+`** -> Run full `cargo test --workspace --all-targets --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny --all-features --workspace --locked check`, Python test suite (`python3 -m unittest discover -s tests/python`), Node WPS tests (`npm test` in `tests/wps` + `node scripts/checks/check_addin_scripts.js`), and a final repository-wide grep for `macos|darwin|apple` to confirm zero stale active references remain.
- **Word/PowerPoint VBA `EqnTide.dotm` / `.bas` files** -> Earlier inspection confirmed VBA files contain no macOS runtime branches (grep hits were only hex-escape comments/binary metadata). Leave VBA add-ins untouched.
