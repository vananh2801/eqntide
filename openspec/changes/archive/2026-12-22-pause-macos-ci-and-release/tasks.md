# Tasks

## 1. Decouple GitHub Actions workflows

- [x] 1.1 Remove `macos-latest` and macOS-only steps from `.github/workflows/ci.yml` and `.github/workflows/build-native.yml`, and remove the macOS `.pkg` file pattern and experimental asset labeling step from `.github/workflows/release.yml`. Verify YAML syntax and `tests/python/test_workflow_security.py` pass.
- [x] 1.2 Create `.github/workflows/macos-candidate.yml` triggered solely by `workflow_dispatch` on a single `macos-latest` ARM64 runner that runs workspace checks (`fmt`, `test`, `clippy`, `doc`, Python/WPS tests), builds and packages `eqntide-<version>-macos-arm64.pkg`, executes the native install/conversion/slice/uninstall smoke test, and uploads the `.pkg` as a workflow artifact using 40-char pinned action SHAs. Verify YAML syntax and `tests/python/test_workflow_security.py` pass.

## 2. Restore four-asset release validation

- [x] 2.1 Revert `expected_assets()` in `scripts/packaging/check_release.py` to require only the four official Windows (`x64`) and Linux (`x64`) assets and update `tests/python/test_release_validation.py` to verify four-asset checksum generation, validation, and missing-asset failure while preserving `tests/python/test_macos_package.py`. Verify `python3 -m py_compile scripts/packaging/check_release.py`, `python3 scripts/packaging/check_release.py`, and `python3 -m unittest discover -s tests/python -p "test_*.py"` pass.

## 3. Update documentation and paused change tracking

- [x] 3.1 Update `README.md` and `docs/MACOS.md` to state that official releases ship Windows (`x64`) and Linux (`x64`) while macOS Apple Silicon binary releases are paused pending real-device testing, documenting both the manual `.github/workflows/macos-candidate.yml` trigger and local Mac build steps. Verify references and links match actual files.
- [x] 3.2 Update `openspec/changes/restore-macos-arm64-support/tasks.md` to reflect that macOS CI/release publication is paused (unchecking reverted release-wiring tasks 7.1 and 7.2 with a brief pause note). Verify `openspec status --change restore-macos-arm64-support --json` parses cleanly.

## 4. Integration and pre-commit verification

- [x] 4.1 Run full repository verification (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, Python/WPS test suites, workflow YAML validation, and `openspec validate pause-macos-ci-and-release --strict`) and confirm zero warnings or failures.
