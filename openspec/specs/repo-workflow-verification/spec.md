# repo-workflow-verification Specification

## Purpose

Defines fast tiered local and CI verification, opt-in visual PNG export tests, build artifact bloat prevention and cleanup, and repository search-ignore and extension-map hygiene for EqnTide.

## Requirements

### Requirement: Visual export PNG generation is opt-in during regular test runs
The visual export integration test suite (`crates/eqntide/tests/export_verification.rs`) SHALL mark its PNG-generating tests as ignored by default so routine `cargo test --workspace` runs skip disk-heavy catalog rendering while explicit visual commands still generate all inspection sheets.

#### Scenario: Standard workspace test skips visual PNG rendering
- **WHEN** a developer runs `cargo test --workspace --all-targets --locked`
- **THEN** the `export_verification` PNG-generation tests are reported as ignored and do not write visual catalog PNGs to `target/test_exports/visual/`

#### Scenario: Explicit visual runner exports inspection sheets
- **WHEN** a developer runs `./tests/run_all.sh --visual` or `cargo test -p eqntide --test export_verification -- --ignored --nocapture`
- **THEN** the visual export tests execute and emit the white-background PNG sheets and `INDEX.md` under `target/test_exports/visual/`

### Requirement: Unified test runners avoid duplicate Rust test execution
The shared test runners (`tests/run_all.sh` and `tests/run_all.bat`) SHALL NOT invoke `conversion_matrix`, `cross_conversion`, or `export_verification` redundantly after running `cargo test --workspace --all-targets`.

#### Scenario: Quick test mode runs each Rust suite once
- **WHEN** a developer runs `./tests/run_all.sh --quick` or `.\tests\run_all.bat --quick`
- **THEN** `cargo test --workspace --all-targets` runs once without re-executing `conversion_matrix` or `cross_conversion` and without running ignored visual PNG exports

#### Scenario: Full test mode adds explicit visual export once
- **WHEN** a developer runs `./tests/run_all.sh` or `.\tests\run_all.bat` without flags
- **THEN** the workspace tests run once and the ignored `export_verification` suite runs once explicitly afterward

### Requirement: Diff-aware verification runner supports fast and full tiers
The repository SHALL provide `scripts/checks/verify.py` with `--fast` (diff-scoped verification for local pre-commit) and `--full` (complete CI/release parity) modes so local iterations avoid unnecessary workspace-wide rebuilds while preserving full validation before release.

#### Scenario: Fast mode scopes checks to changed crates and subsystems
- **WHEN** `python3 scripts/checks/verify.py --fast` runs on a diff touching only `crates/eqntide/`
- **THEN** it checks `cargo fmt --all --check`, runs `cargo clippy` and `cargo test` scoped to affected packages, and skips unrelated WPS/Python/rustdoc checks

#### Scenario: Fast mode runs matching subsystem checks for non-Rust edits
- **WHEN** `python3 scripts/checks/verify.py --fast` runs on a diff touching `locales/`, `addins/`, or `scripts/`
- **THEN** it executes the matching locale sync, shared add-in sync, icon check, Python `py_compile`/unittest, or WPS Node regression checks automatically

#### Scenario: Full mode mirrors CI verification gates
- **WHEN** `python3 scripts/checks/verify.py --full` runs
- **THEN** it executes `cargo fmt --all --check`, workspace `clippy` and `test`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, `check_workspace.py`, `check_release.py`, locale/shared add-in/icon checks, Python tests, WPS checks, and `cargo deny` when available

### Requirement: Push to main triggers lightweight CI without heavy native packaging
The CI workflow (`.github/workflows/ci.yml`) SHALL run `workflow-lint`, `architecture`, `test`, and `licenses` on pushes to `main` touching repository paths, while running the heavy `packages` (`build-native.yml`) job only on pull requests, reusable workflow calls (`release.yml`), and manual dispatches.

#### Scenario: Direct push to main runs lightweight verification jobs
- **WHEN** a commit touching code or scripts is pushed directly to `main`
- **THEN** `workflow-lint`, `architecture`, `test`, and `licenses` execute on GitHub Actions and `packages` is skipped

#### Scenario: Tagged release or pull request still runs native packaging
- **WHEN** a `v*` tag triggers `.github/workflows/release.yml` or a pull request targets `main`
- **THEN** `packages` (`build-native.yml`) executes after the verification jobs pass

### Requirement: Development profile limits debuginfo bloat while keeping backtraces
The root workspace manifest (`Cargo.toml`) SHALL configure `[profile.dev]` with `debug = "line-tables-only"` and `[profile.dev.package."*"]` with `debug = false` so local builds avoid gigabytes of third-party DWARF symbols while retaining file-and-line panic backtraces for workspace crates.

#### Scenario: Dev test build retains workspace line tables without third-party DWARF bloat
- **WHEN** `Cargo.toml` is parsed by Cargo or repository checks
- **THEN** `[profile.dev]` specifies `debug = "line-tables-only"` and `[profile.dev.package."*"]` specifies `debug = false`

### Requirement: Build cleanup helper prunes stale workspace artifacts without wiping dependency cache
The repository SHALL provide `scripts/packaging/clean_build.py` to remove stale workspace crate artifacts (`cargo clean --workspace`) while preserving compiled third-party dependencies, with opt-in flags to prune cross-target outputs, `target/doc`, `target/test_exports`, and older `dist/` versions.

#### Scenario: Default build cleanup keeps third-party crates warm
- **WHEN** `python3 scripts/packaging/clean_build.py` runs in default mode
- **THEN** it executes `cargo clean --workspace` (supporting `--dry-run`) without deleting compiled third-party dependency crates or `dist/`

#### Scenario: Opt-in flags clean extra build outputs and old dist versions
- **WHEN** `python3 scripts/packaging/clean_build.py` is invoked with `--cross`, `--doc`, `--exports`, or `--dist-keep N`
- **THEN** it removes only the requested target subdirectories or retains only the `N` newest version folders per platform under `dist/`

### Requirement: Search ignore files exclude archived OpenSpec history and build directories
The repository SHALL commit `.ignore` and `.rgignore` files excluding `openspec/changes/archive/`, `target/`, `dist/`, and `vendor/` so AI and developer search tools do not pull historical archives or build outputs into active context.

#### Scenario: Default ripgrep search ignores archived changes
- **WHEN** ripgrep searches the repository root without `--no-ignore`
- **THEN** matches inside `openspec/changes/archive/`, `target/`, `dist/`, and `vendor/` are excluded while active specs under `openspec/specs/` remain searchable
