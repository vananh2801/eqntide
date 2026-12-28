# Tasks

## 1. Align `apps/cli` with `eqntide::service`

- [x] 1.1 Route `apps/cli/src/cli/conversion.rs` through `eqntide::service::convert_document_with_cancel_and_diagnostics`, align CLI `--font-size` validation bounds to `1.0..=200.0`, and use `eqntide::version::release_version()` on all platforms in `apps/cli/src/cli/mod.rs`; add/update CLI tests covering `1.0`/`200.0` bounds, out-of-range rejection, and version reporting, and verify with `cargo test -p eqntide-cli --all-targets --locked`.

## 2. Engine Packaging Separation, Module Splits & Narrower `pub` Surface

- [x] 2.1 Move PPTX ZIP/XML generation out of `crates/eqntide/src/service/pptx_omml.rs` into a packaging module (`crates/eqntide/src/docx/pptx_omml.rs` or `crates/eqntide/src/pptx.rs`), return `Error::Zip` for ZIP write failures, and verify with `cargo test -p eqntide`.
- [x] 2.2 Split oversized core modules cleanly: `omml/decode.rs` into `omml/decode/{mod,runs,structures,accents,tables}.rs`, `ole.rs` into `ole/{mod,reader,writer,metafile}.rs`, `docx/package.rs` into `docx/package/{mod,xml_helpers,tests}.rs` (using `tempfile::NamedTempFile::new_in` + `tempfile::tempdir()` instead of custom `TempFileGuard` / `std::env::temp_dir()`), and move inline tests out of `render/layout/row.rs`; verify with `cargo test -p eqntide --all-targets --locked`.
- [x] 2.3 Extract shared low-level LaTeX cursor/braced-argument/delimiter/depth-guard scanning helpers shared by `crates/eqntide/src/latex/extensions/mod.rs` and `crates/eqntide/src/latex/extensions/scripts.rs`, and narrow unused low-level internal `pub` items in `ole`, `docx`, `mtef`, and `render` to `pub(crate)` without breaking workspace crates or integration tests; verify with `cargo test --workspace --all-targets --locked`.

## 3. Consolidate `crates/eqntide-bridge`

- [x] 3.1 Store `Box<SessionOutput>` in `SessionState::Ready` (removing `#[allow(clippy::large_enum_variant)]`), deduplicate equation-output fields in `protocol.rs` DTOs preserving exact wire JSON, and replace telescoping `create_session*` / `start_bridge_server*` methods with structured request/config types; verify with `cargo test -p eqntide-bridge --all-targets --locked`.
- [x] 3.2 Add `SessionManager::snapshot(&self, id)` so `GET /session/:id` acquires the session mutex once, decompose `server/session_routes/update.rs` to eliminate the 11 repetitive 12-argument `record_session_error` blocks, deduplicate `record_session_error`/`record_event_report`, `sanitize_dialog_text`/`sanitize_log_message`, `truncate_diagnostic_preview`/`truncate_chars`, and `server/auth.rs::ensure_private_dir` (delegating to `eqntide::config::ensure_private_dir`), and replace stray `eprintln!` calls in `server/` with `log`; verify with `cargo test -p eqntide-bridge --all-targets --locked`.

## 4. Workspace Verification

- [x] 4.1 Update `docs/CODING_CONVENTIONS.md` if module paths changed and pass all four precommit gates (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`).
