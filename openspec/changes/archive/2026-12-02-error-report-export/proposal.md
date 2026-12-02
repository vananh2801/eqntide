# Proposal

## Why

When equation conversion or editing fails during Toggle TeX, Insert, Edit, or DOCX conversion (`OMML <-> MathType`), users currently see only brief alerts or stderr lines without the failing equation payload or environment context needed to reproduce the bug. Exporting structured, privacy-safe error report bundles to a user-configurable folder—paired with a direct GitHub issue reporting action in the desktop **About** tab—makes troubleshooting and bug reporting fast and reliable across both `eqntide-desktop` and `eqntide-cli`.

## What Changes

- Add a shared Rust error report exporter (`src/diagnostics/`) used by `eqntide-desktop`, the local HTTP bridge (`desktop` or `eqntide-cli --server`), and `eqntide-cli` DOCX conversion (`OMML <-> MathType`):
  - Exports one self-contained directory bundle per user action or CLI/batch run whenever one or more errors occur, named `eqntide-error_<YYYYMMDD_HHMMSS>_<operation>/` (for example `toggle-tex`, `insert`, `edit`, `convert-omml`, `convert-mathtype`).
  - Writes a human-readable Markdown report (`<bundle-name>.md`) inside the bundle containing version, OS/arch, runner/host metadata, operation, target mode, font size, and numbered per-error diagnostics.
  - Saves binary or oversized equation payloads (such as `ole.bin`, `.emf`, `.wmf`) into a `payloads/` subdirectory inside the bundle, automatically deduplicating colliding filenames (e.g., `ole.bin`, `ole_2.bin`) and linking them cleanly from the Markdown report.
  - Enforces a retention cap of at most 50 `eqntide-error_*` bundles in the configured directory (pruning only EqnTide-owned bundles, never unrelated user files).
  - Redacts personal information (never writes full user filesystem paths, usernames, hostnames, or bridge auth tokens).
  - Explicitly excludes legacy `upgrade` operations (planned for removal).
- Capture per-equation failure details and raw payloads in `src/docx/` (`pipeline.rs` and `to_omml.rs`) so both CLI and Desktop Batch DOCX runs record actionable diagnostics instead of dropping them to `log::error!`.
- Share the configured export folder path between Desktop, Bridge, and CLI via `error_report_dir` in `settings.json` (defaulting to `<data_local_dir>/error-reports`), with an optional `--error-report-dir <DIR>` override flag on `eqntide-cli`.
- Add **Error Reports** and **Support** controls to the Desktop **About** tab (`desktop/src/app/about_ui.rs`): display active export directory, **Choose folder…**, **Open folder**, **Reset default**, and **Report an Issue on GitHub** (opening a validated pre-filled `https://github.com/vananh2801/eqntide/issues/new` URL in the system browser).

## Capabilities

### New Capabilities
- `error-report-export`: Per-action/per-run Markdown + `payloads/` error report bundle export across Toggle TeX, Insert, Edit, and Convert DOCX (`OMML <-> MathType`) on Desktop, Bridge, and CLI, with 50-bundle retention, filename deduplication, and PII redaction.
- `desktop-issue-reporting`: Desktop **About** tab UI for configuring/opening/resetting the error report directory and launching a validated pre-filled GitHub new-issue form in the system browser.

### Modified Capabilities
- `desktop-settings-persistence`: Persist and sanitize the optional `error_report_dir` preference in `settings.json` with immediate atomic save so Desktop, Bridge, and CLI resolve the same export directory.

## Impact

- **Core crate (`src/`)**: New `src/diagnostics/` module, structured equation failure diagnostics in `src/docx/{options,job,pipeline,to_omml}.rs`, bridge error-recording hooks in `src/bridge/server/`, and CLI integration + `--error-report-dir` flag in `src/cli/`.
- **Desktop crate (`desktop/`)**: `Settings::error_report_dir` in `desktop/src/settings.rs`, About UI controls and GitHub issue URL builder in `desktop/src/app/about_ui.rs` / `desktop/src/update.rs` (or support helper), editor/session error hooks in `desktop/src/app/{session,events}.rs`, and batch diagnostic export in `desktop/src/batch.rs`.
- **Dependency on Change 1**: Builds directly on `centralize-addin-compute` so chunked Toggle TeX batches (`action_id`), Insert/Edit sessions (`session_id`), and host add-in errors (`/diagnostics/client-error`) automatically aggregate into one bundle per user action.
- **Out of scope**: Legacy `upgrade` operations, automatic background uploading/telemetry, and GitHub API authentication (issue reporting opens the user's browser directly).
