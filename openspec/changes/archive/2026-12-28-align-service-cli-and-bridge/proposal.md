# Proposal

## Why

Document conversion, engine internals, and bridge adapters currently bypass or repeat established boundaries: `apps/cli` skips `eqntide::service` to call `eqntide::docx` directly (using a narrower `font_pt` range `4.0..=72.0` vs `1.0..=200.0` and dropping prerelease version suffixes on non-macOS builds), `service/pptx_omml.rs` embeds raw ZIP/XML generation inside the orchestration layer, several core modules exceed single-responsibility size limits (`omml/decode.rs`, `ole.rs`, `docx/package.rs`, dual scanners in `latex/extensions/`), and `eqntide-bridge` repeats 12-field equation output structs, 6-method telescoping constructors, and verbose route boilerplate.

## What Changes

- Route `apps/cli` document conversion through `eqntide::service::convert_document_with_cancel_and_diagnostics`, aligning `font_pt` validation (`1.0..=200.0`), atomic staging, default output path and diagnostic report helpers, and `eqntide::version::release_version()` across all OS targets.
- Move raw PPTX ZIP/XML generation out of `crates/eqntide/src/service/pptx_omml.rs` into a packaging module (returning `Error::Zip` for ZIP errors), narrow the overly wide crate-root `pub` surface in `crates/eqntide/src/lib.rs`, and split oversized core modules (`omml/decode.rs`, `ole.rs`, `docx/package.rs`, shared scanner in `latex/extensions/`, `render/layout/row.rs`).
- Consolidate `eqntide-bridge` internals: reuse `SessionOutput` across `SessionState::Ready` and protocol DTOs, replace 6 `create_session*` and 6 `start_bridge_server*` telescoping functions with structured options/config types, decompose `server/session_routes/update.rs`, deduplicate ANSI/control sanitization, report recording, char truncation, and `ensure_private_dir`, acquire the session mutex once per `GET /session/:id`, and replace stray `eprintln!` calls with `log`.

## Capabilities

### New Capabilities
<!-- None; this change aligns existing CLI, engine service, and bridge capabilities. -->

### Modified Capabilities
- `docx-smart-conversion`: Align CLI document conversion with the shared `eqntide::service` validation range (`1.0..=200.0` pt), atomic staging, and full release version reporting across Windows, Linux, and macOS.
- `bridge-addin-compute`: Preserve wire compatibility while tightening bridge session/route ownership, single-snapshot session reads, and PPTX/service error categorization.

## Impact

- Affects `crates/eqntide/src/{lib,ole,omml,docx,latex,render,service,error}*`, `crates/eqntide-bridge/src/{protocol,session,server}*`, `apps/cli/src/cli/*`, and shared batch/report integration with `apps/desktop/src/batch/`.
- Depends on Wave 1 (`unify-math-symbol-metadata`) landing first to avoid merge conflicts in `crates/eqntide`.
- Detailed `specs/`, `design.md`, and `tasks.md` will be authored after Wave 1 is archived.
