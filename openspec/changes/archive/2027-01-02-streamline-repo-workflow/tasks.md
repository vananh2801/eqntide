# Tasks

## 1. OpenSpec Consolidation, Archive Pruning, and Context Diet

- [x] 1.1 Record the baseline requirement count across all 59 specs via `openspec list --specs --json`, consolidate the 59 specs into the 15 domain specs defined in `design.md`, remove the superseded spec directories, and verify with `openspec list --specs --json` and `openspec validate --all` that zero requirements were lost and all specs validate cleanly
- [x] 1.2 Migrate the Linux idle comparison summary from `openspec/changes/archive/2026-12-10-reduce-desktop-idle-work/benchmark.md` into `docs/DESKTOP_IDLE_BENCHMARK.md`, update the archive references in `docs/KNOWN_ISSUES.md`, `docs/REFACTOR_BASELINE.md`, and `docs/OFFICE_ADDIN_NATIVE_TESTS.md`, remove the 175 old folders under `openspec/changes/archive/` while keeping `openspec/changes/archive/.gitkeep`, and verify zero broken links remain via `grep -rn "openspec/changes/archive" docs/ scripts/ tests/ .github/ AGENTS.md README.md`
- [x] 1.3 Add `.ignore` and `.rgignore` excluding `openspec/changes/archive/`, `target/`, `dist/`, and `vendor/`, and verify via `rg --files` that archived changes and build outputs are excluded while `openspec/specs/` remains searchable
- [x] 1.4 Split historical per-change verification logs from `docs/TESTING.md` into `docs/VERIFICATION_HISTORY.md`, leaving `docs/TESTING.md` as a compact active runbook (<200 lines) with a link to the history doc, and verify all referenced test commands and relative links are intact

## 2. OpenSpec Governance and Extension Map

- [x] 2.1 Write `docs/EXTENSION_MAP.md` (<150 lines) mapping exact single-owner hook points for adding notation/LaTeX packages, desktop tabs/dialogs/shortcuts, bridge/plugin integrations, and Office/WPS add-in actions, and verify every referenced file path exists in the repository
- [x] 2.2 Populate `openspec/config.yaml` with concise workspace context, change-sizing rules, mandatory `Reuse & File Budget` design rule, domain-spec targeting rules, and `apply`/`archive` guidance, and verify `openspec instructions proposal --change "streamline-repo-workflow" --json` loads the config without errors

## 3. Tiered Fast Verification and Lightweight Push CI

- [x] 3.1 Mark the four PNG-generating tests in `crates/eqntide/tests/export_verification.rs` with `#[ignore = "visual export: run with ./tests/run_all.sh --visual or cargo test -p eqntide --test export_verification -- --ignored --nocapture"]`, deduplicate `tests/run_all.sh` and `tests/run_all.bat` so `--quick` runs `cargo test --workspace --all-targets` once without visual PNG export and `--visual` runs `--ignored`, and verify both `cargo test -p eqntide --test export_verification` (4 ignored) and `python3 -m unittest tests/python/test_windows_dev_scripts.py` pass
- [x] 3.2 Implement `scripts/checks/verify.py` (`--fast` diff-scoped mode and `--full` CI-parity mode) and add unit tests in `tests/python/test_verify_runner.py` covering Rust crate dependency fan-out, non-Rust subsystem triggers (Python, WPS, locales, shared add-in, icons, workflow YAML, `Cargo.toml`/`deny.toml`), and `--full` command selection; verify `python3 -m py_compile scripts/checks/verify.py` and `python3 -m unittest tests/python/test_verify_runner.py` pass
- [x] 3.3 Update `AGENTS.md` and `.agents/skills/eqntide-precommit/SKILL.md` to reference `docs/EXTENSION_MAP.md` and use `python3 scripts/checks/verify.py --fast` for routine pre-commit checks and `--full` before release/cross-cutting pushes, and verify both files stay concise and consistent
- [x] 3.4 Add a `push` trigger on `main` (with the existing `paths:` filter) to `.github/workflows/ci.yml` and gate the `packages` job with `if: github.event_name != 'push'`, then verify `.github/workflows/ci.yml` passes `python3 -m unittest tests/python/test_workflow_security.py` and YAML syntax validation

## 4. Build Artifact Bloat Prevention and Cleanup

- [x] 4.1 Add `[profile.dev]` `debug = "line-tables-only"` and `[profile.dev.package."*"]` `debug = false` to root `Cargo.toml` and verify `cargo check -p eqntide --locked` succeeds without warnings
- [x] 4.2 Implement `scripts/packaging/clean_build.py` (default `cargo clean --workspace`, plus `--dry-run`, `--cross`, `--doc`, `--exports`, and `--dist-keep N`) with unit tests in `tests/python/test_clean_build.py`, update `.agents/skills/eqntide-release/SKILL.md` to invoke it during version bumps, and verify `python3 -m py_compile scripts/packaging/clean_build.py`, `python3 scripts/packaging/clean_build.py --dry-run`, and `python3 -m unittest tests/python/test_clean_build.py` pass

## 5. End-to-End Workflow Validation

- [x] 5.1 Run `python3 scripts/checks/verify.py --full` across the repository and confirm formatting, Clippy, workspace tests, rustdoc, workspace architecture, release checks, locale/shared add-in/icon sync, Python tests, WPS tests, and `cargo deny` all pass with zero warnings

## Workflow follow-up

- Archive `streamline-repo-workflow` with `openspec archive` (syncing `repo-workflow-verification` into `openspec/specs/`) after all tasks and verification pass.
- Verify `openspec list --specs` reports the 16 consolidated specs cleanly and `git status --short` shows only intended changes.
