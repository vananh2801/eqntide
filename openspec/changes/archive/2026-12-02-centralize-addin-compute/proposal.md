# Proposal

## Why

The four Office and WPS add-ins (`word-template/EqnTide.bas`, `powerpoint-template/EqnTide.bas`, `wps-addin/main.js`, and `wps-slides-addin/main.js`, totaling ~7,500 lines of VBA and JavaScript) currently duplicate LaTeX delimiter scanning, escaped-dollar handling, bare-formula heuristics, XML equation detection, and per-item HTTP conversion loops. Running conversions one snippet at a time over sequential HTTP calls limits multi-equation toggle throughput and scatters conversion and host-side errors across four codebases, preventing centralized diagnostics and unified per-action error grouping.

## What Changes

- Add centralized Rust bridge compute endpoints shared by both `eqntide-desktop` and `eqntide-cli --server`:
  - `POST /analyze/latex`: Scans text for delimited LaTeX spans (`$...$`, `$$...$$`, `\[...\]`, `\(...\)`) with escaped `\$` handling, delimiter bounds validation, caret-enclosing match lookup, and bare-formula detection, returning UTF-16 code-unit offsets for direct use by Word VBA, PowerPoint VBA, and WPS JS.
  - `POST /convert/snippets`: Converts a chunked batch of snippets in parallel using Rayon while preserving deterministic item order, per-item error isolation, and aggregate summary counts (`found`, `converted`, `skipped`, `errors`).
  - `POST /diagnostics/client-error`: Receives structured host-side errors (VBA/COM and WPS JS failures during Toggle TeX, Insert, or Edit) into a single Rust bridge pipeline.
- Extend bridge request DTOs (`ConvertSnippetRequest`, `ConvertSnippetsRequest`, `SessionOpenRequest`, `SessionUpdateRequest`) with backward-compatible optional metadata (`action_id`, `source_app`, `operation`) so all requests belonging to one user action or session correlate cleanly on the Rust side.
- Refactor all four add-ins (`word-template`, `powerpoint-template`, `wps-addin`, `wps-slides-addin`) into thin host DOM/COM adapters that delegate LaTeX scanning, chunked parallel snippet conversion, and error reporting to the Rust bridge while keeping document selection, range replacement, Undo records, font continuation, and slide shape placement in host code.
- Preserve existing `/convert/snippet`, `/convert`, and `/session/*` routes with full backward compatibility for older add-ins.

## Capabilities

### New Capabilities
- `bridge-addin-compute`: Centralized Rust bridge endpoints for UTF-16-aware LaTeX scanning, parallel batch snippet conversion, action/session correlation metadata, and client-side error ingestion.

### Modified Capabilities
- `bridge-and-parser-security`: Extend loopback Host/Origin/token authentication and request/batch resource bounds to cover `/analyze/latex`, `/convert/snippets`, and `/diagnostics/client-error`.
- `office-addin-batch-reliability`: Delegate LaTeX scanning, chunked parallel batch snippet conversion, and client-side error reporting from the Office and WPS add-ins to the Rust bridge while preserving bounded chunking, UI responsiveness, and replacement fidelity.

## Impact

- **Core crate (`src/`)**: New compute/analysis helpers in `src/service/`, extended DTOs in `src/bridge/protocol.rs`, session operation tracking in `src/bridge/session.rs`, and new authenticated routes in `src/bridge/server/`.
- **Office & WPS add-ins**: `word-template/EqnTide.bas` (plus rebuilt `.dotm`), `powerpoint-template/EqnTide.bas` (plus rebuilt `.ppam`), `wps-addin/main.js`, and `wps-slides-addin/main.js`.
- **Foundation for follow-up change**: Establishes the unified `action_id`/`session_id`/`operation` and client-error pipeline consumed by the subsequent `error-report-export` change.
- **Out of scope**: Legacy `upgrade` workflows (scheduled for future removal) and exporting error report bundles to disk (handled in `error-report-export`).
