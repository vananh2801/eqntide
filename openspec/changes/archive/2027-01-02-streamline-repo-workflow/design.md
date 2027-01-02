# Design

## Context

See `proposal.md` for motivation and scope. Current measurements established five concrete constraints:
- `openspec/specs/` holds 59 specs (8,414 lines; 21 `desktop-*`, 11 `office-*`, many 24–60 lines), and `openspec/changes/archive/` holds 175 folders (1,035 files, 6.1 MB) with no `.ignore`/`.rgignore`.
- `openspec/config.yaml` is still the empty default template.
- `crates/eqntide/tests/export_verification.rs` runs 4 PNG-rendering tests during every `cargo test --workspace`, and `tests/run_all.sh`/`tests/run_all.bat` re-run `conversion_matrix`, `cross_conversion`, and `export_verification`.
- `.github/workflows/ci.yml` omits a `push` trigger on `main`, while coupling heavy `build-native.yml` packaging directly to `ci.yml`.
- `target/` reached 23 GB (with `eqntide-desktop` alone at 12.6 GiB across 29 hash directories and 8 incremental caches) because version bumps change workspace hashes under default `debug = 2` for all crates.

## Goals / Non-Goals

**Goals:**
- Reduce AI search and spec-reading context by removing archive noise from default searches/working tree and consolidating 59 specs into 15 cohesive domain specs (~250–650 lines each) plus `repo-workflow-verification`.
- Enforce reuse and structural consistency before code is written via `openspec/config.yaml` and a concise `docs/EXTENSION_MAP.md`.
- Cut routine local verification time dramatically via `#[ignore]` on visual exports, a diff-aware `scripts/checks/verify.py`, and lightweight `push`-to-`main` CI.
- Stop `target/` from ballooning across version bumps while keeping third-party dependency compilation caches warm.

**Non-Goals:**
- Rewriting Git history to purge old archives (a regular `git rm` keeps full history intact under `v1.18.0` and earlier commits).
- Changing any runtime behavior in the five Rust crates or Office/WPS add-ins.
- Splitting existing multi-thousand-line test files in this change (instead, establish the rule for new tests and defer retroactive test refactoring).

## Reuse & File Budget

- **Reused existing infrastructure**:
  - `scripts/checks/check_workspace.py`, `scripts/checks/check_addin_scripts.js`, `scripts/packaging/check_release.py`, `scripts/sync_addin_locales.py`, `scripts/sync_addin_shared.py`, `scripts/assets/render_icons.py`, `scripts/assets/generate_palette_icons.py` — orchestrated by `scripts/checks/verify.py` instead of duplicating check logic.
  - `cargo clean --workspace` — wrapped by `scripts/packaging/clean_build.py` rather than hand-parsing Cargo's internal `target/` hash layout.
  - Existing `.github/workflows/ci.yml`, `tests/run_all.sh`, `tests/run_all.bat`, `AGENTS.md`, and `.agents/skills/eqntide-{precommit,release}/SKILL.md` — updated in place.
- **Justified new files**:
  - `.ignore` and `.rgignore` — standard ripgrep/fd/agent search exclusion files.
  - `docs/EXTENSION_MAP.md` — compact (<150 lines) single-owner extension point index referenced from `AGENTS.md` and `openspec/config.yaml`.
  - `docs/VERIFICATION_HISTORY.md` — archival destination for historical per-change verification logs extracted from `docs/TESTING.md`.
  - `scripts/checks/verify.py` + `tests/python/test_verify_runner.py` — single diff-aware local/CI verification entrypoint and its unit tests.
  - `scripts/packaging/clean_build.py` + `tests/python/test_clean_build.py` — version-bump artifact cleanup helper and its unit tests.

## Decisions

### 1. Consolidate 59 specs into 15 domain specs (plus `repo-workflow-verification`)
- **Decision**: Merge the 59 fragmented specs into 15 flat kebab-case domain specs (~250–650 lines each) preserving every existing requirement and scenario losslessly:
  1. `engine-latex-catalog` (`latex-command-standardization`, `ordinary-math-operators`, `geometry-symbol-notation`, `text-and-unit-space-fidelity`)
  2. `engine-science-notation` (`physics-notation`, `physics-equation-conversion`)
  3. `engine-codecs-conversion` (`mtef-decode-fidelity`, `mtef-latex-source`, `omml-font-compatibility`, `omml-structural-validity`, `docx-parallel-conversion`, `docx-smart-conversion`, `error-report-export`)
  4. `engine-render-layout` (`math-box-layout`, `math-font-backend`, `mathml-render-and-arrow-parity`)
  5. `tikz-support` (`tikz-compilation`, `desktop-tikz-editor`, `office-tikz-integration`)
  6. `bridge-runtime-security` (`addin-communication-bounds`, `bridge-addin-compute`, `bridge-and-parser-security`)
  7. `desktop-canvas-and-typing` (`desktop-canvas-editing`, `desktop-canvas-crisp-zoom`, `desktop-latex-typing`, `desktop-system-equations`)
  8. `desktop-palette-and-pins` (`desktop-palette-navigation`, `desktop-pinned-formulas`)
  9. `desktop-shell-and-theme` (`desktop-ui-theme`, `desktop-keyboard-zone-navigation`, `desktop-modal-dialogs`, `desktop-status-bar`, `desktop-i18n`, `desktop-window-activation`, `desktop-software-renderer`)
  10. `desktop-settings-and-app` (`desktop-settings-persistence`, `desktop-settings-tooltips`, `desktop-custom-shortcuts`, `desktop-update-check`, `desktop-issue-reporting`)
  11. `desktop-batch-and-export` (`desktop-batch-conversion`, `desktop-standalone-export`)
  12. `office-addin-platform` (`office-addin-batch-reliability`, `office-addin-mutation-safety`, `office-addin-dialogs`, `office-addin-i18n`, `office-addin-icons`)
  13. `office-document-equations` (`office-equation-baseline-diagnostics`, `office-equation-double-click`, `office-inline-equation-formatting`, `office-insert-equation-shortcut`, `office-toggle-display-equations`, `wps-mathtype-ole-insertion`)
  14. `office-presentations` (`powerpoint-macro-addin`, `wps-slides-addin`)
  15. `repo-governance-and-release` (`ci-supply-chain-security`, `project-licensing`, `release-packaging`, `workspace-dependency-policy`)
  - Plus `repo-workflow-verification` added by archiving this change (16 specs total).
- **Rationale**: Keeps every spec readable in a single bounded file read while eliminating 24–60 line micro-specs that force agents to open 5–10 files per feature. Flat kebab-case matches existing `openspec` usage.
- **Alternative considered**: Keeping all 59 specs or merging into 6–8 mega-specs (>1,500 lines each). Rejected because 59 causes discovery fragmentation and >1,500-line specs bloat context.

### 2. Prune 175 historical archives from working tree and add `.ignore`/`.rgignore`
- **Decision**: `git rm -r` the 175 historical folders under `openspec/changes/archive/`, keep `openspec/changes/archive/.gitkeep`, migrate the Linux idle comparison summary referenced by `docs/KNOWN_ISSUES.md` into `docs/DESKTOP_IDLE_BENCHMARK.md`, update the two plain-text archive mentions in `docs/REFACTOR_BASELINE.md` and `docs/OFFICE_ADDIN_NATIVE_TESTS.md`, and add `.ignore`/`.rgignore` excluding `openspec/changes/archive/`, `target/`, `dist/`, and `vendor/`.
- **Rationale**: Zero scripts, tests, or CI jobs read `openspec/changes/archive/`. Removing 1,035 obsolete files cleans IDE/agent indexing immediately while Git history (`v1.18.0`) preserves every archived artifact verbatim.

### 3. Populate `openspec/config.yaml` and add `docs/EXTENSION_MAP.md`
- **Decision**: Configure `openspec/config.yaml` with:
  - Concise `context` (5-crate workspace boundaries, Windows+Linux / Word+PPT+WPS hosts, consult `docs/EXTENSION_MAP.md` before proposing new files/modules, batch same-domain work rather than creating micro-changes).
  - Artifact `rules`: `proposal` (state out-of-scope, avoid single-command micro-changes), `design` (require a `Reuse & File Budget` section justifying every new file/folder and naming reused registries/helpers), `specs` (target the consolidated domain specs; avoid new micro-specs), `tasks` (include verification via `verify.py` and split new test suites <400 lines instead of appending to >1,500-line test files).
  - `operations` guidance for `apply` and `archive` (use `verify.py --fast` during iteration, keep verification summaries concise, avoid appending bulky per-change logs to `docs/TESTING.md`).
- **Rationale**: Embeds anti-duplication and context-hygiene rules directly into OpenSpec's instruction pipeline where AI reads them automatically.

### 4. Tiered diff-aware verification (`scripts/checks/verify.py`) + opt-in `export_verification` + `push` CI
- **Decision**:
  - Add `#[ignore = "visual export: run with ./tests/run_all.sh --visual or cargo test -p eqntide --test export_verification -- --ignored --nocapture"]` to the 4 tests in `crates/eqntide/tests/export_verification.rs`.
  - Update `tests/run_all.sh` and `tests/run_all.bat` so `--quick` runs `cargo test --workspace --all-targets` once (skipping ignored visual exports and duplicate matrix runs), default mode appends the single `--ignored` visual export run, and `--visual` runs only `export_verification -- --ignored --nocapture`.
  - Implement `scripts/checks/verify.py` using stdlib Python only:
    - Detects changed paths via `git status --porcelain` + `git diff --name-only HEAD` (or `--base <ref>`).
    - Maps changed Rust crates to affected packages using the known workspace dependency graph (`eqntide` -> all dependents or `-p eqntide` + dependents; leaf crates like `apps/desktop` or `apps/cli` -> only that crate!).
    - In `--fast` mode: runs `cargo fmt --all --check`, `cargo clippy -p <affected> --all-targets --locked -- -D warnings`, `cargo test -p <affected> --all-targets --locked`, skips `cargo doc` unless public Rust headers/docs changed (or `--doc` passed), and conditionally runs `check_workspace.py`, `sync_addin_locales.py --check`, `sync_addin_shared.py --check`, `generate_palette_icons.py --check`, `render_icons.py --check`, Python `py_compile`/unittest, WPS checks, and `cargo deny` strictly when matching paths changed.
    - In `--full` mode: runs every workspace/CI check unconditionally.
  - In `.github/workflows/ci.yml`: add `push: branches: [main]` with the same `paths:` filter, and gate the `packages` job with `if: github.event_name != 'push'` so direct pushes to `main` get full Linux+Windows test/clippy/doc/deny verification without paying for heavy AlmaLinux container + NSIS packaging on every commit.
- **Rationale**: Eliminates the 4-way drift between `AGENTS.md`, `eqntide-precommit`, `run_all.sh`, and `ci.yml`, slashes local turnaround time, and adds a real CI safety net on `main`.
- **Alternative considered**: Running `cargo doc --workspace` and all 5 crates on every local edit. Rejected because it makes small desktop/CLI/docs edits slow and wastes agent turns.

### 5. `target/` bloat prevention and `clean_build.py`
- **Decision**:
  - Add `[profile.dev]` `debug = "line-tables-only"` and `[profile.dev.package."*"]` `debug = false` in root `Cargo.toml`.
  - Add `scripts/packaging/clean_build.py`:
    - Default mode runs `cargo clean --workspace` (removes all stale workspace crate hashes and incremental caches while keeping compiled third-party crates intact).
    - Opt-in flags: `--dry-run`, `--cross` (removes `target/x86_64-*`), `--doc` (`cargo clean --doc`), `--exports` (`target/test_exports`), `--dist-keep N` (prunes older version directories per platform under `dist/` and stale `windows-stage/` dirs).
  - Document running `python3 scripts/packaging/clean_build.py` in `.agents/skills/eqntide-release/SKILL.md` right after bumping `[workspace.package].version`.
- **Rationale**: Directly addresses the 20–200 GB `target/` growth caused by version bumps and full DWARF debuginfo, without forcing full 300-crate rebuilds.
- **Alternative considered**: Running full `cargo clean`. Rejected because wiping compiled third-party crates (`wgpu`, `egui`, `eframe`, `zbus`, `aws-lc-sys`) adds minutes to the next build.

## Risks / Trade-offs

- [Spec consolidation could accidentally drop a requirement or alter a scenario] -> Count total `### Requirement:` headings before and after consolidation and run `openspec validate --all` (or `openspec list --specs --json`) to verify requirement counts match 1:1.
- [`--fast` mode could miss a cross-crate breakage if dependency mapping is incomplete] -> Compute reverse workspace dependents from `Cargo.toml` / `cargo metadata` (so editing `eqntide` tests dependent crates, while editing `apps/desktop` or `apps/cli` tests only that leaf crate), and rely on `push`-to-`main` CI + `--full` before release.
- [`debug = "line-tables-only"` reduces local variable visibility in `gdb`/`lldb`] -> Developers needing full local-variable DWARF debugging can pass `CARGO_PROFILE_DEV_DEBUG=2` on demand; panic/test backtraces with file and line numbers remain intact by default.
- [Adding `push` to `ci.yml` must preserve supply-chain security tests] -> Verify `tests/python/test_workflow_security.py` and `actionlint` assumptions (pinned SHAs, no macOS jobs, valid `if:` expression on reusable `packages` job).

## Migration Plan

1. Consolidate the 59 specs into 15 domain specs, migrate the one archive doc link, and remove the 175 archived folders via `git rm` (keeping `.gitkeep`).
2. Add `.ignore`, `.rgignore`, `docs/EXTENSION_MAP.md`, `docs/VERIFICATION_HISTORY.md`, slim `docs/TESTING.md`, and populate `openspec/config.yaml`.
3. Update `Cargo.toml`, `export_verification.rs`, `tests/run_all.{sh,bat}`, add `scripts/checks/verify.py` and `scripts/packaging/clean_build.py` with Python tests, and update `AGENTS.md`, both skills, and `.github/workflows/ci.yml`.
4. Validate with `python3 scripts/checks/verify.py --full` and `openspec validate --all`.
5. Rollback (if needed): standard `git revert`; all removed archives remain recoverable from tag `v1.18.0`.
