# Tasks

## 1. Remove macOS CI, packaging, install scripts, and docs

- [x] 1.1 Delete `.github/workflows/macos-candidate.yml`, `scripts/packaging/package_macos.py`, `scripts/packaging/macos_wps.py`, `scripts/packaging/macos-scripts/`, `scripts/packaging/macos-wps/`, `scripts/install/uninstall-macos.sh`, `scripts/checks/check_macos_install.py`, `scripts/checks/probe_macos_wps.sh`, `tests/python/test_macos_package.py`, `tests/wps/test_macos_payload.js`, `docs/MACOS.md`, and the abandoned change `openspec/changes/restore-macos-arm64-support/`. Verify `git status` shows only intended deletions and `openspec list --json` no longer lists `restore-macos-arm64-support`.
- [x] 1.2 Remove macOS target dispatch from `scripts/packaging/package_native.py` and the `Darwin*)` branch from `scripts/install/install-addin.sh`, and update `tests/python/test_native_integration.py` to verify that any `*-apple-darwin` target is rejected before staging. Verify `python3 -m unittest tests/python/test_native_integration.py tests/python/test_workflow_security.py` passes.
- [x] 1.3 Update `README.md` and `.agents/skills/eqntide-release/SKILL.md` to declare Windows (`x64`) and Linux (`x64`) as the sole supported platforms with no macOS references, and verify no broken links to `docs/MACOS.md` or `macos-candidate.yml` remain.

## 2. Clean up Rust bridge and CLI crates

- [x] 2.1 Remove `crates/eqntide-bridge/src/macos_wps/`, its `pub mod macos_wps;` export in `crates/eqntide-bridge/src/lib.rs`, the `[target.'cfg(target_os = "macos")'.dependencies]` `roxmltree` section in `crates/eqntide-bridge/Cargo.toml`, and macOS `.app` bundle lookup paths/tests in `crates/eqntide-bridge/src/server/mod.rs`, `crates/eqntide-bridge/src/server/addin_assets.rs`, and `crates/eqntide-bridge/src/server/addin_assets/tests.rs`. Verify `cargo test -p eqntide-bridge --all-targets` passes with zero warnings.
- [x] 2.2 Remove `target_os = "macos"` branches, the `--wps` CLI option, `WpsAction`, and `/Applications/EqnTide.app` startup helpers from `apps/cli/src/cli/mod.rs`. Verify `cargo test -p eqntide-cli --all-targets` passes with zero warnings.

## 3. Clean up Rust desktop crate and locales

- [x] 3.1 Delete `apps/desktop/macos_url.m` and remove the `xcrun clang` / `AppKit` compilation block from `apps/desktop/build.rs`. Verify `cargo check -p eqntide-desktop --all-targets` succeeds cleanly.
- [x] 3.2 Remove `InstallMode::MacOsPkg`, `macos_install_mode`, `open_macos_installer`, macOS updater UI branches, and corresponding unit tests from `apps/desktop/src/update/{mod.rs, check.rs, check/tests.rs, install.rs}`, `apps/desktop/src/app/about/updates.rs`, and `apps/desktop/src/app/tests/update_tests.rs`. Remove the 6 macOS-only keys (`about.download_installer`, `about.macos_notice`, `bridge.wps_setup_failed`, `bridge.wps_updated`, `update.macos_package_failed`, `update.open_macos_installer`) from `locales/{en,vi,ru}/desktop.json`. Verify `cargo test -p eqntide-desktop update` passes.
- [x] 3.3 Remove `Event::WpsNotice` and all `target_os = "macos"` runtime/IPC/event-loop branches from `apps/desktop/src/events.rs`, `apps/desktop/src/app/events.rs`, `apps/desktop/src/runtime.rs`, `apps/desktop/src/instance.rs`, `apps/desktop/src/instance/tests.rs`, `apps/desktop/src/wgpu_runner/event_loop.rs`, and `apps/desktop/src/app/tests/clipboard_tests.rs`. Verify `cargo test -p eqntide-desktop instance clipboard` passes.
- [x] 3.4 Remove `Cmd` alias parsing/docs and `target_os = "macos"` keyboard/shortcut branches and tests from `apps/desktop/src/shortcuts.rs`, `apps/desktop/src/app/keyboard/mod.rs`, `apps/desktop/src/app/completion/keys.rs`, `apps/desktop/src/app/session.rs`, `apps/desktop/src/ui/scroll.rs`, and `apps/desktop/src/app/tests/shortcut_tests.rs`. Verify `cargo test -p eqntide-desktop shortcut` passes.

## 4. Clean up WPS JavaScript add-ins and dependency policy

- [x] 4.1 Remove macOS path candidates (`~/Library/Application Support/com.eqntide.EqnTide/`) and `/usr/bin/open` launch branches from `addins/shared/wps/scripts/{data_paths.js, bridge.js}` and synchronize identical updates into `addins/wps-docs/scripts/` and `addins/wps-slides/scripts/`. Update `tests/wps/test_entry_scripts.js` and `tests/python/test_addin_locales.py` to cover only Linux and Windows paths, and verify `node scripts/checks/check_addin_scripts.js`, `npm test` (in `tests/wps`), and `python3 -m unittest tests/python/test_addin_shared.py tests/python/test_addin_locales.py` pass.
- [x] 4.2 Remove `x86_64-apple-darwin` and `aarch64-apple-darwin` from `deny.toml` and remove the `cfg(target_os = "macos")` case from `tests/python/test_workspace_architecture.py`. Verify `cargo deny --all-features --workspace --locked check advisories licenses bans sources` (if installed) and `python3 -m unittest tests/python/test_workspace_architecture.py` pass.

## 5. Full workspace verification

- [x] 5.1 Run full EqnTide precommit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`), all Python unit tests (`python3 -m unittest discover -s tests/python`), all WPS Node tests (`npm test` in `tests/wps`), and strict OpenSpec validation (`openspec validate drop-macos-support --strict`).
- [x] 5.2 Run a repository-wide grep for `macos`, `darwin`, `apple`, `MacOsPkg`, `macos_wps`, and `Cmd+` outside `.git`, `target`, `dist`, `CHANGELOG.md`, and `openspec/changes/archive/` to confirm zero stale active macOS references remain.
