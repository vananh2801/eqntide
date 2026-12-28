# Design

## Context

See `proposal.md` for motivation. Wave 1 (`unify-math-symbol-metadata`) already landed canonical symbol/classification metadata in `crates/eqntide`. Remaining structural debt spans `crates/eqntide` (`lib.rs`, `omml/decode.rs`, `ole.rs`, `docx/package.rs`, `latex/extensions/`, `render/layout/row.rs`, `service/pptx_omml.rs`), `apps/cli/src/cli/`, and `crates/eqntide-bridge/src/{protocol,session,server}`.

## Goals / Non-Goals

**Goals:**
- Make `eqntide::service::convert_document_with_cancel_and_diagnostics` the single document-conversion entry point for `apps/cli`, aligning `font_pt` bounds (`1.0..=200.0`), atomic file staging, and `eqntide::version::release_version()` across all platforms.
- Separate raw PPTX ZIP/XML packaging out of `crates/eqntide/src/service/` and return `Error::Zip` for archive failures.
- Split oversized engine modules (`omml/decode.rs`, `ole.rs`, `docx/package.rs`, `render/layout/row.rs`), share common LaTeX scanning primitives between `latex/extensions/mod.rs` and `scripts.rs`, and narrow unnecessarily `pub` internal APIs without breaking any workspace crate or test.
- Eliminate repeated 12-field output structs, 6-method telescoping constructors, duplicate sanitization/report/truncation/dir helpers, 6x mutex locking on `GET /session/:id`, and stray `eprintln!` calls in `crates/eqntide-bridge/`.

**Non-Goals:**
- Changing HTTP wire JSON schemas, endpoints, status codes, or auth headers used by Office/WPS add-ins.
- Touching `apps/desktop/src/**` (desktop batch cleanup stays in Wave 2B `refactor-desktop-app-state-and-shell` so file ownership stays clean).
- Touching `crates/eqntide-bridge/src/macos_wps/` or `server/auth.rs` macOS WPS paths (owned by `restore-macos-arm64-support`).

## Decisions

### 1. CLI through `eqntide::service` and shared default output/report helpers
- Route `apps/cli/src/cli/conversion.rs` through `eqntide::service::convert_document_with_cancel_and_diagnostics` (using `eqntide::service::ConvertDocumentRequest` and `DocumentTarget`) instead of calling `eqntide::docx::*` directly.
- Align CLI `--font-size` validation to `1.0..=200.0` (matching `eqntide::service::document`) and unconditionally use `eqntide::version::release_version()` in `apps/cli/src/cli/mod.rs` across Linux, Windows, and macOS.
- Keep `eqntide::docx::package` atomic staging backed by `tempfile::NamedTempFile::new_in(parent)` (removing the custom `TempFileGuard` and replacing `std::env::temp_dir()` in `package.rs` tests with `tempfile::tempdir()`).

### 2. Core engine decomposition and narrower `pub` surface
- Move `crates/eqntide/src/service/pptx_omml.rs` ZIP/XML construction to `crates/eqntide/src/docx/pptx_omml.rs` (or `crates/eqntide/src/pptx.rs`), keeping `service/snippet.rs` as a thin orchestrator and propagating `Error::Zip`.
- Split oversized files into cohesive submodules matching existing patterns:
  - `omml/decode.rs` -> `omml/decode/{mod,runs,structures,accents,tables}.rs` (mirroring `omml/encode/`).
  - `ole.rs` -> `ole/{mod,reader,writer,metafile}.rs`.
  - `docx/package.rs` -> `docx/package/{mod,xml_helpers,tests}.rs` (separating OOXML XML helpers and 250 lines of inline tests).
  - `render/layout/row.rs` -> move its 585-line inline test module into `render/layout/row/tests.rs` (or `row_tests.rs`) and keep `row.rs` focused on layout.
  - `latex/extensions/` -> extract shared low-level cursor/braced-arg/command-name/depth-guard scanning primitives used by both `Scanner` (`mod.rs`) and `ScriptRewriter` (`scripts.rs`).
- Narrow internal `pub` items in `ole`, `docx`, `mtef`, and `render` to `pub(crate)` where no external crate or integration test calls them; keep every symbol used by `crates/eqntide/tests/`, `eqntide-editor`, `eqntide-bridge`, `eqntide-cli`, and `eqntide-desktop` intact.

### 3. Bridge DTO, constructor, and route consolidation
- Store `Box<SessionOutput>` inside `SessionState::Ready` (eliminating `#[allow(clippy::large_enum_variant)]` and duplicated 12-field definitions) and flatten/embed `SessionOutput` cleanly in `protocol.rs` DTOs using `#[serde(flatten)]` (verified wire-identical via existing `server/tests.rs`).
- Replace the 6 telescoping `SessionManager::create_session*` methods with a `NewSessionRequest` builder/struct (keeping thin compatibility wrappers only if external callers outside `eqntide-bridge` need them, or updating the few workspace call sites cleanly) and replace the 6 `start_bridge_server*` functions with `BridgeServerConfig`.
- Decompose `server/session_routes/update.rs` (428 lines) using a small `SessionUpdateError` / helper closure to eliminate 11 repetitive 12-argument `record_session_error` blocks; deduplicate `record_session_error` / `record_event_report`, `sanitize_dialog_text` / `sanitize_log_message`, `truncate_diagnostic_preview` / `truncate_chars`, and `server/auth.rs::ensure_private_dir` (delegate to `eqntide::config::ensure_private_dir`).
- Add a single `SessionManager::snapshot(&self, id)` method so `GET /session/:id` acquires the mutex once instead of 6 times, and replace stray `eprintln!` in `server/mod.rs` and `session_routes.rs` with `log::warn!`/`log::info!`.

## Risks / Trade-offs

- [Changing `#[serde(flatten)]` on bridge protocol structs could alter JSON field serialization (`skip_serializing_if`)] -> Run the full 3,289-line `eqntide-bridge::server::tests` and `compute::tests` suites to verify exact wire JSON compatibility.
- [Narrowing `pub` exports in `crates/eqntide` could break integration tests or downstream workspace crates] -> Compile and test all 5 workspace crates with `--all-targets` before finishing.
