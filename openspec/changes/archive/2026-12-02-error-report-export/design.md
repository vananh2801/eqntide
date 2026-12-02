# Design

## Context

See [proposal.md](./proposal.md) for motivation and capability scope.

Currently:
- Desktop settings persist at `ProjectDirs::from("com", "eqntide", "EqnTide").config_dir().join("settings.json")` (`desktop/src/settings.rs`), and core `eqntide` already reads `settings.json` in `src/bridge/session.rs` (`load_target_mode_from_settings`).
- Desktop crash logs use `ProjectDirs::data_local_dir().join("logs")` (`desktop/src/main.rs`).
- `src/docx/options.rs` exposes `ConversionSummary { found, converted, skipped, errors }` with no per-equation diagnostic records; `src/docx/{job,to_omml}.rs` only call `log::error!`.
- `desktop/src/app/about_ui.rs` renders version info, GitHub link, and on-demand update checks using `ui.ctx().open_url(...)`, and `desktop/src/runtime.rs` already provides cross-platform `open_folder(&Path)`.
- Change 1 (`centralize-addin-compute`) provides `action_id`, `session_id`, `source_app`, `operation`, and `POST /diagnostics/client-error` on the local bridge.

## Goals / Non-Goals

**Goals:**
- Provide one core Rust diagnostic exporter (`src/diagnostics/`) used by Desktop, Bridge, and CLI.
- Produce clean, self-contained bundle folders (`eqntide-error_<YYYYMMDD_HHMMSS>_<operation>/`) with `<folder>.md` and an on-demand `payloads/` folder for binary/file equation payloads (deduplicated filenames).
- Group all failures from one Toggle TeX click (`action_id`), one Insert/Edit session (`session_id`), or one CLI/Desktop Batch DOCX run into a single bundle folder.
- Enforce strict 50-bundle retention (pruning only `eqntide-error_*` folders), PII redaction, and atomic file writes via `tempfile`.
- Expose folder configuration and a pre-filled **Report an Issue on GitHub** action in the Desktop **About** tab, persisted in `settings.json` so CLI and Bridge share it automatically.

**Non-Goals:**
- Exporting error reports for legacy `upgrade` operations (planned for removal).
- Automatic background telemetry, crash-dump uploading, or GitHub API token authentication.
- Replacing existing `desktop_panic.log` / `desktop_error.log` crash handlers.

## Decisions

### 1. Bundle Directory Layout & Deduplicated `payloads/` Storage
- **Choice**: Each failing action/run creates a directory under the configured export root (default `<data_local_dir>/error-reports`):
  ```text
  <error_report_dir>/
    eqntide-error_<YYYYMMDD_HHMMSS>_<operation>/
      eqntide-error_<YYYYMMDD_HHMMSS>_<operation>.md
      payloads/                     # created only when at least one binary/file payload is attached
        ole.bin
        ole_2.bin
  ```
- **Operation slugs**: `toggle-tex`, `insert`, `edit`, `convert-omml`, `convert-mathtype` (sanitized kebab-case).
- **Filename deduplication**: Before writing a payload file into `payloads/`, sanitize the suggested basename (ASCII alphanumerics, `.`, `-`, `_`, strip directory separators) and check existence; if `<stem>.<ext>` exists, try `<stem>_2.<ext>`, `<stem>_3.<ext>`, etc.
- **Payload size guard**: Cap each individual saved payload file (e.g., 2 MiB) and total payloads per bundle (e.g., 16 MiB), noting truncation in the Markdown entry if a corrupted archive contains an oversized blob.
- **Rationale**: Binary payloads (`ole.bin`, `.emf`, `.wmf`) are directly inspectable and drop straight into regression tests, while the `.md` report remains concise and readable.
- **Alternative considered**: Embedding base64 blobs inline inside a single `.md` file. Rejected because base64 OLE/EMF streams make Markdown reports unreadable and harder to extract for reproduction.

### 2. Action/Session Grouping Registry & Atomic Rewrites
- **Choice**: Maintain a thread-safe in-memory `ErrorReportRecorder` (keyed by correlation key such as `action:<action_id>` or `session:<session_id>`, with a bounded LRU/TTL map so idle entries expire after e.g. 1 hour) that maps a correlation key to its active bundle folder.
- **Write strategy**: Each time a new error arrives for an existing correlation key, append to the bundle's in-memory entry list (or existing bundle state), write any new binary payload atomically via `tempfile::NamedTempFile::new_in(payloads_dir)`, and rewrite `<bundle>.md` atomically via `tempfile::NamedTempFile::new_in(bundle_dir)` so concurrent bridge threads never produce half-written Markdown.
- **Legacy fallback**: If an older add-in sends `/convert/snippet` without `action_id`, coalesce consecutive errors with the same operation within a short window (e.g., 5 seconds) or create a new bundle if idle.
- **CLI & Desktop Batch**: Each CLI invocation or Desktop Batch run creates one explicit `BatchReportSession` passed through the run; if zero errors occur, no folder is ever created on disk.

### 3. Structured Equation Diagnostics in `src/docx/`
- **Choice**: Add an `EquationDiagnostic` struct (`equation_index`, `part_name`, `stage`, `message`, `payload_kind`, `text_payload: Option<String>`, `binary_payload: Option<(String, Vec<u8>)>`) and provide a companion reporting variant or field (keeping `ConversionSummary` backward-compatible or adding `diagnostics: Vec<EquationDiagnostic>` on detailed conversion APIs for `pipeline` and `to_omml`, leaving `upgrade` untouched).
- **Desktop Batch Worker IPC**: Extend `WorkerEvent::Item` / `ConvertDocumentResponse` (or a sibling optional `diagnostics` field on `WorkerEvent::Item`) so `--batch-worker` returns structured per-equation failures (or writes directly to the parent-supplied bundle directory path) so multi-file Desktop Batch runs produce one consolidated bundle folder per **Convert** click.
- **Rationale**: Currently `--batch-worker` has no `log` subscriber and drops `log::error!` output completely. Capturing structured diagnostics at the source in `src/docx/{job,to_omml}.rs` fixes both CLI and Desktop Batch simultaneously.

### 4. Shared `error_report_dir` Persistence & PII Redaction
- **Choice**:
  - Add `pub(crate) error_report_dir: Option<String>` to `desktop::settings::Settings` (`#[serde(default, skip_serializing_if = "Option::is_none")]`), sanitized to reject empty strings, null bytes, or relative paths.
  - Add a shared reader in `src/diagnostics/config.rs` reading `error_report_dir` from `ProjectDirs::from("com", "eqntide", "EqnTide").config_dir().join("settings.json")`, defaulting to `ProjectDirs::data_local_dir().join("error-reports")`.
  - Add `--error-report-dir <DIR>` on `eqntide-cli` (highest precedence, does not mutate `settings.json`).
  - Redaction helper (`redact_pii`): strips directory prefixes from document paths (keeping only `file_name()`), scrubs home-directory prefixes (`$HOME`, `USERPROFILE`) from error messages if present, and never records auth headers, tokens, usernames, or hostnames.
- **Retention**: After creating a new bundle directory, list immediate child directories in the export root whose name starts with `eqntide-error_` and is a directory; sort chronologically by name (UTC `YYYYMMDD_HHMMSS` prefix + suffix) and `remove_dir_all` only the oldest entries beyond 50.

### 5. Desktop About Tab & Pre-filled GitHub Issue URL
- **Choice**:
  - In `desktop/src/app/about_ui.rs`, add two clean sections below **Updates**:
    1. **Error Reports**: Displays resolved folder path (with `(default)` suffix when unset) and buttons **Choose folder…** (async `rfd::FileDialog::pick_folder()` via new `Event::ErrorReportDir(PathBuf)`), **Open folder** (`create_dir_all` + `runtime::open_folder`), and **Reset default** (enabled when custom path is set).
    2. **Support**: **Report an Issue on GitHub** button opening a URL built by a dedicated pure helper `build_github_issue_url(version, os, arch)` validated against `https://github.com/vananh2801/eqntide/issues/new` via `update::is_trusted_release_url` (or shared trusted-URL validator) and dispatched via `ui.ctx().open_url(egui::OpenUrl::new_tab(...))`.
  - **URL pre-fill**: Percent-encode `title` and `body` query parameters containing EqnTide version, OS/arch, concise steps template, and a reminder to zip/attach the relevant folder from the Error Reports directory. Keep URL well under 1,500 chars for cross-browser compatibility.

## Risks / Trade-offs

- **[Risk] User selects a non-empty shared folder like `Desktop` or `Documents`** → Mitigation: Retention cleanup strictly filters for directories prefixed with `eqntide-error_` (and containing `<name>.md`), guaranteeing unrelated user files/folders are never touched.
- **[Risk] Read-only or unwritable custom `error_report_dir`** → Mitigation: Export failures must NEVER crash conversion or mask the original user error; log/surface a concise warning and fall back cleanly.
- **[Risk] `rfd::FileDialog::pick_folder()` blocking the UI thread** → Mitigation: Spawn folder picker on a background thread and send `Event::ErrorReportDir(PathBuf)` back to the event loop, matching `batch_ui.rs` and `background.rs`.
- **[Risk] Simultaneous bundles created in the same second** → Mitigation: If `eqntide-error_<YYYYMMDD_HHMMSS>_<operation>` already exists for a *different* action, disambiguate with `_2`, `_3` (matching both folder name and `<folder>.md` filename).

## Migration Plan

1. Implement `src/diagnostics/` (config resolution, PII redaction, bundle writer with atomic `tempfile` writes, filename deduplication, 50-bundle retention) with thorough `tempfile::tempdir()` unit tests.
2. Add structured `EquationDiagnostic` capture in `src/docx/{options,job,pipeline,to_omml}.rs` (excluding `upgrade`) and wire into `src/cli/` (`--error-report-dir` + stderr notice).
3. Wire `ErrorReportRecorder` into `src/bridge/server/` (Toggle TeX single/batch, session open/update, and `/diagnostics/client-error`).
4. Add `error_report_dir` persistence in `desktop/src/settings.rs`, wire Desktop editor/session and `--batch-worker` error reporting, and implement the **Error Reports** + **Support** (**Report an Issue on GitHub**) sections in `desktop/src/app/about_ui.rs`.
