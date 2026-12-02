# Tasks

## 1. Core LaTeX Scanner and Parallel Batch Snippet Service

- [x] 1.1 Implement `src/service/latex_scan.rs` covering `$...$`, `$$...$$`, `\[...\]`, `\(...\)` scanning, escaped `\$` parity, delimiter bounds validation, caret-enclosing lookup, bare-formula heuristics, and exact UTF-16 code-unit offsets; verify with unit tests covering Vietnamese Unicode text, escaped dollars, cross-paragraph rejections, and caret lookups via `cargo test --lib service::latex_scan`
- [x] 1.2 Implement parallel batch snippet conversion (`convert_snippets`) in `src/service/mod.rs` using Rayon with deterministic output ordering, per-item `400`/`422`/`500` error isolation, and aggregate `found`/`converted`/`skipped`/`errors` summary counts; verify with unit tests mixing valid and unsupported equations via `cargo test --lib service::tests`

## 2. Bridge Protocol, Auth Bounds, and New HTTP Routes

- [x] 2.1 Extend `src/bridge/protocol.rs` with request/response DTOs for `POST /analyze/latex`, `POST /convert/snippets`, and `POST /diagnostics/client-error`, plus `#[serde(default)]` optional `action_id`, `source_app`, and `operation` fields on existing snippet/session DTOs; verify serde backward compatibility with legacy JSON payloads via `cargo test --lib bridge`
- [x] 2.2 Update `src/bridge/session.rs` to track inferred session `operation` (`"insert"` when initial `data` is empty, `"edit"` otherwise) across open/get/update lifecycle and expose an internal diagnostic event hook; verify with unit tests in `src/bridge/session.rs`
- [x] 2.3 Wire authenticated `POST /analyze/latex`, `POST /convert/snippets` (enforcing `MAX_BATCH_SNIPPETS` and `MAX_BODY_BYTES`), and `POST /diagnostics/client-error` routes in `src/bridge/server/`; verify loopback Host/Origin/token auth, batch-limit rejection, parallel execution, and client-error ingestion via `cargo test --lib bridge::server::tests`

## 3. WPS Writer and WPS Slides Add-in Refactor

- [x] 3.1 Refactor `wps-addin/main.js` to call `POST /analyze/latex` for LaTeX scanning/caret/bare detection, dispatch size-bounded chunked batches with one `action_id` to `POST /convert/snippets` while keeping progressive replacement and progress pane updates, and forward host JS errors to `POST /diagnostics/client-error`; verify JavaScript syntax (`node --check wps-addin/main.js`) and existing add-in checks
- [x] 3.2 Refactor `wps-slides-addin/main.js` to call `POST /analyze/latex`, `POST /convert/snippets` (with shared `action_id` and `source_app: "wps_slides"`), and `POST /diagnostics/client-error`; verify JavaScript syntax (`node --check wps-slides-addin/main.js`) and slide toggle/edit payload formatting

## 4. Word and PowerPoint VBA Add-in Refactor

- [x] 4.1 Add a compact cursor-based JSON array/object parser helper to `word-template/EqnTide.bas`, refactor Toggle LaTeX to use `POST /analyze/latex` and size-bounded chunked `POST /convert/snippets` with a shared `action_id` and `source_app: "word"`, forward VBA errors to `POST /diagnostics/client-error`, and rebuild the `.dotm` template via `word-template/build_dotm.py`; verify template build succeeds cleanly
- [x] 4.2 Add the JSON array/object parser helper to `powerpoint-template/EqnTide.bas`, refactor Toggle LaTeX and Insert/Edit error paths to use `POST /analyze/latex`, `POST /convert/snippets` (`source_app: "powerpoint"`), and `POST /diagnostics/client-error`, and rebuild the `.ppam` template via `powerpoint-template/build_ppam.py`; verify template build succeeds cleanly

## 5. Workspace Verification

- [x] 5.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` and verify zero warnings or failures
