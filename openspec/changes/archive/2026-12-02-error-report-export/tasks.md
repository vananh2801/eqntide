# Tasks

## 1. Core Diagnostics Bundle Exporter and Shared Path Config

- [x] 1.1 Create `src/diagnostics/` module resolving `error_report_dir` from `settings.json` (defaulting to `<data_local_dir>/error-reports`) with validation/sanitization and PII redaction helpers (document basenames only, home-dir scrubbing, no auth tokens/usernames); verify with unit tests using `tempfile::tempdir()` via `cargo test --lib diagnostics`
- [x] 1.2 Implement atomic bundle writer (`eqntide-error_<YYYYMMDD_HHMMSS>_<operation>/<bundle>.md` + on-demand `payloads/` with filename deduplication like `ole.bin`, `ole_2.bin` and size caps), per-action/session grouping registry, and 50-bundle retention pruning only `eqntide-error_*` folders; verify multi-error appending, deduplication, unrelated-file preservation, and 50-folder retention via `cargo test --lib diagnostics`

## 2. DOCX Per-Equation Diagnostics and CLI Integration

- [x] 2.1 Capture structured per-equation failure diagnostics (index, XML part, stage, error message, and failing OMML/OLE/EMF/WMF payload) in `src/docx/options.rs`, `src/docx/job.rs`, `src/docx/pipeline.rs`, and `src/docx/to_omml.rs` (explicitly excluding `src/docx/upgrade.rs`); verify failing equations return structured diagnostics with binary/text payloads via `cargo test --lib docx`
- [x] 2.2 Wire `src/cli.rs`, `src/cli/dispatch.rs`, and `src/cli/conversion.rs` with `--error-report-dir <DIR>`, export one bundle per failing CLI `OMML <-> MathType` run (never for `--upgrade`), and print `Error report saved: <path>` to stderr; verify single-file, directory-batch, `--error-report-dir` override, and `--upgrade` exclusion via `cargo test --lib cli`

## 3. Bridge Server Diagnostics Wiring

- [x] 3.1 Wire `ErrorReportRecorder` into `src/bridge/server/` (`convert_routes.rs`, `session_routes.rs`, and `POST /diagnostics/client-error`) so Toggle TeX errors group by `action_id` (with short-window fallback for legacy add-ins) and Insert/Edit errors (including `/session/open` parse failures and `/session/:id/update` failures) group by `session_id`; verify end-to-end bundle creation for Toggle TeX, Insert, Edit, and client errors via `cargo test --lib bridge::server::tests`

## 4. Desktop Settings Persistence, Editor/Batch Hooks, and About UI

- [x] 4.1 Add `error_report_dir: Option<String>` to `desktop/src/settings.rs` with sanitization (rejecting empty, relative, or null-byte paths) and atomic persistence; verify round-trip and invalid-path fallback via `cargo test -p eqntide-desktop settings`
- [x] 4.2 Wire desktop error recording for standalone/session editor failures (`desktop/src/app/session.rs`, `desktop/src/app/events.rs`) and `OMML <-> MathType` batch runs (`desktop/src/batch.rs`, excluding `upgrade_*` targets), surfacing a concise status notification when a bundle is saved; verify batch worker diagnostic reporting and upgrade exclusion via `cargo test -p eqntide-desktop batch`
- [x] 4.3 Add **Error Reports** (**Choose folder…**, **Open folder**, **Reset default**) and **Support** (**Report an Issue on GitHub** with validated pre-filled `https://github.com/vananh2801/eqntide/issues/new?...` URL) sections to `desktop/src/app/about_ui.rs` and `desktop/src/app/events.rs`; verify URL builder/validation and About UI controls via `cargo test -p eqntide-desktop`

## 5. Workspace Verification

- [x] 5.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` and verify zero warnings or failures
