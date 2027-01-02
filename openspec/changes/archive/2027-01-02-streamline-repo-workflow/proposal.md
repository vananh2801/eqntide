# Proposal

## Why

Repository maintenance and AI-assisted development have accumulated four compounding bottlenecks: 59 fragmented OpenSpec specs plus 175 archived changes (1,035 files, 6.1 MB) with an empty `openspec/config.yaml` and no search ignore rules inflate context and invite micro-changes; lacking an extension-point map and reuse gate makes new features prone to structural drift and duplicated code; running visual export tests on every `cargo test` alongside four workspace-wide pre-commit commands slows down every iteration; and bumping `[workspace.package].version` with full dev debuginfo causes `target/` to balloon past 20–200 GB. Streamlining the repository workflow now prepares a clean, fast, low-context foundation before upcoming multi-domain additions such as Chemistry support and plugin-based Ink-to-LaTeX.

## What Changes

- **OpenSpec consolidation and context diet**:
  - Consolidate the 59 existing specs under `openspec/specs/` into 15 cohesive domain specs (~250–650 lines each) without dropping requirements.
  - Remove the 175 historical change folders from `openspec/changes/archive/` in the working tree (preserving complete history in Git and tag `v1.18.0`), migrating the one live archive link in `docs/KNOWN_ISSUES.md` into `docs/DESKTOP_IDLE_BENCHMARK.md` and updating text mentions in `docs/REFACTOR_BASELINE.md` and `docs/OFFICE_ADDIN_NATIVE_TESTS.md`.
  - Add `.ignore` and `.rgignore` to exclude `openspec/changes/archive/`, `target/`, `dist/`, and `vendor/` from default code searches.
  - Split historical per-change verification logs out of `docs/TESTING.md` so the active test runbook stays compact.
- **OpenSpec governance and anti-duplication guardrails**:
  - Populate `openspec/config.yaml` with concise project context, change-sizing rules (batch same-domain work; avoid micro-changes), a mandatory `Reuse & File Budget` design rule, and lean apply/archive guidance.
  - Add a compact `docs/EXTENSION_MAP.md` (<150 lines) documenting single-owner extension points for notation packages, desktop UI tabs/dialogs/shortcuts, bridge/plugins, and Office add-in actions.
- **Tiered fast verification aligned across local and CI**:
  - Mark the PNG-rendering tests in `crates/eqntide/tests/export_verification.rs` with `#[ignore]` so regular `cargo test --workspace` no longer renders 36+ catalog/visual PNGs on every run, and remove duplicate test invocations from `tests/run_all.sh` and `tests/run_all.bat`.
  - Add a single diff-aware verification runner `scripts/checks/verify.py` with `--fast` (diff-scoped crates, clippy, tests, and matching Python/WPS/locale/icon/workspace checks) and `--full` (CI/release parity including `cargo doc`, `cargo deny`, and `check_release.py`), updating `AGENTS.md` and `.agents/skills/eqntide-precommit/SKILL.md` to use it.
  - Add a lightweight `push` trigger on `main` in `.github/workflows/ci.yml` that runs verification jobs without triggering heavy native package builds (`build-native.yml` remains on `pull_request`, `workflow_call`, and `workflow_dispatch`).
- **Build artifact bloat prevention and cleanup**:
  - Set `[profile.dev]` `debug = "line-tables-only"` and `[profile.dev.package."*"]` `debug = false` in root `Cargo.toml` to shrink `target/` and speed up test linking while preserving file:line backtraces.
  - Add `scripts/packaging/clean_build.py` (wrapping `cargo clean --workspace` so third-party dependency builds stay warm, plus opt-in flags `--cross`, `--doc`, `--exports`, and `--dist-keep N`) and document it in `.agents/skills/eqntide-release/SKILL.md` as a standard version-bump step.

## Capabilities

### New Capabilities
- `repo-workflow-verification`: Tiered diff-scoped local/CI verification, opt-in visual export tests, lightweight `main` push CI gating, `target/` bloat prevention and cleanup, and repository search-ignore and extension-map hygiene.

### Modified Capabilities
- None. (Existing behavior requirements across `ci-supply-chain-security`, `release-packaging`, `workspace-dependency-policy`, and `project-licensing` remain intact and are preserved losslessly when consolidating the 59 specs into domain specs.)

## Impact

- **OpenSpec & Docs**: `openspec/config.yaml`, `openspec/specs/**`, `openspec/changes/archive/**`, `.ignore`, `.rgignore`, `AGENTS.md`, `.agents/skills/eqntide-precommit/SKILL.md`, `.agents/skills/eqntide-release/SKILL.md`, `docs/EXTENSION_MAP.md`, `docs/TESTING.md`, `docs/DESKTOP_IDLE_BENCHMARK.md`, `docs/KNOWN_ISSUES.md`, `docs/REFACTOR_BASELINE.md`, `docs/OFFICE_ADDIN_NATIVE_TESTS.md`.
- **Rust / Tests / Scripts / CI**: Root `Cargo.toml`, `crates/eqntide/tests/export_verification.rs`, `tests/run_all.sh`, `tests/run_all.bat`, `scripts/checks/verify.py`, `scripts/packaging/clean_build.py`, `tests/python/` unit tests for the new scripts, and `.github/workflows/ci.yml`.
- **Runtime behavior**: No end-user runtime behavior changes in `eqntide`, `eqntide-editor`, `eqntide-bridge`, `eqntide-cli`, `eqntide-desktop`, or Office/WPS add-ins.
