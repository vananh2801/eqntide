# Design

## Context

See `proposal.md` for motivation. On `main`, the partial rollout of `restore-macos-arm64-support` added `macos-latest` to both `ci.yml` (`test`) and `build-native.yml` (`build`), extended `check_release.py` to require five assets including `.pkg`, and added a macOS `(Experimental)` asset-labeling step in `release.yml`. Meanwhile, the main `openspec/specs/release-packaging/spec.md` still specifies the four Windows/Linux assets, and most macOS Rust and Python logic already runs unit tests on Linux and Windows (`eqntide_bridge::macos_wps`, desktop update selection tests, and `tests/python/test_macos_package.py`).

## Goals / Non-Goals

**Goals:**
- Guarantee that PR checks and `v*` tag releases never wait on or fail due to GitHub-hosted macOS runner availability.
- Keep official releases honest and aligned with verified platforms (Windows `x64` and Linux `x64`, 4 assets + `SHA256SUMS.txt`).
- Consolidate macOS verification and packaging into a single on-demand `workflow_dispatch` job (`macos-candidate.yml`) using one runner slot instead of two sequential slots.
- Retain existing macOS Rust code, packaging scripts, and cross-platform unit tests so re-enabling macOS later requires minimal work.

**Non-Goals:**
- Deleting macOS Rust modules (`macos_wps.rs`, `macos_url.m`, desktop macOS update handoff), `scripts/packaging/package_macos.py`, `scripts/packaging/macos_wps.py`, or `tests/python/test_macos_package.py`.
- Adding scheduled (`cron`) macOS runs or asynchronous post-release attachment of `.pkg` files (which would mutate published releases and invalidate `SHA256SUMS.txt`).
- Archiving `restore-macos-arm64-support`.

## Decisions

### 1. Decouple via `macos-candidate.yml` instead of `continue-on-error`
Using `continue-on-error: true` on macOS inside `ci.yml` / `build-native.yml` would still cause PRs and tagged releases to wait in the runner queue whenever `macos-latest` stalls, and would still complicate deterministic `SHA256SUMS.txt` validation. Moving macOS into a separate `workflow_dispatch`-only workflow completely isolates the main Windows/Linux pipeline while letting maintainers generate a candidate `.pkg` artifact on demand.

### 2. Single macOS runner slot for test + build + smoke install
Previously, every CI run queued `macos-latest` twice in series (`test`, then `packages -> build-native`). In `.github/workflows/macos-candidate.yml`, a single `macos-latest` job performs:
1. Checkout, Python 3.12, Node 22, Rust stable (`aarch64-apple-darwin`, `rustfmt`, `clippy`), and `uname -m = arm64` check.
2. `cargo fmt --all --check`, `cargo test`, `cargo clippy`, `cargo doc`, Python packaging/add-in tests, and WPS JS tests.
3. Rebuild VBA add-ins (for staging parity), `cargo build --workspace --release --locked --target aarch64-apple-darwin`, `package_native.py --target aarch64-apple-darwin`, install/verify/conversion/architecture/minos/uninstall smoke test, and `actions/upload-artifact`.

All external actions use the exact 40-character commit SHAs already pinned in `ci.yml` and `build-native.yml`, keeping `tests/python/test_workflow_security.py` and `actionlint` green.

### 3. Restore four-asset release contract in `check_release.py` and `release.yml`
Revert `expected_assets()` in `scripts/packaging/check_release.py` to return only the four official assets (`.tar.gz`, `.deb`, `.rpm`, `-setup.exe`), remove `dist/*/*/*.pkg` and the `Label the experimental macOS installer` step from `release.yml`, and update `tests/python/test_release_validation.py` accordingly. Keep `package_native.py` and `test_macos_package.py` able to package ARM64 macOS locally and inside `macos-candidate.yml`.

### 4. Honest documentation and paused tracking
Update `README.md` and `docs/MACOS.md` to state that official releases ship Windows (`x64`) and Linux (`x64`) while macOS binary releases are paused pending real-device testing, pointing interested testers to local builds and the manual `macos-candidate.yml` workflow. Update `openspec/changes/restore-macos-arm64-support/tasks.md` to uncheck the reverted release/CI publication items (7.1, 7.2) and note that the change is paused until a tester is available.

## Risks / Trade-offs

- **Silent compile drift in macOS-only Rust/Obj-C code** (`#[cfg(target_os = "macos")]`, `apps/desktop/macos_url.m`) → Mitigated because cross-platform unit tests (`macos_wps`, update check/install, `test_macos_package.py`) still run on Linux/Windows CI, and maintainers can trigger `macos-candidate.yml` manually before resuming macOS work or after platform-touching refactors.
- **Older `v1.12.4-beta.2`..`v1.14.1-beta.4` tags remain unchanged** → Historical tags and their `SHA256SUMS.txt` stay untouched; future tags cleanly ship the four verified Windows/Linux assets.
