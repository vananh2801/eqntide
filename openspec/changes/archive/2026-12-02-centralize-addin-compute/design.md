# Design

## Context

See [proposal.md](./proposal.md) for motivation and capability scope.

Currently:
- `word-template/EqnTide.bas` (1,274 lines), `powerpoint-template/EqnTide.bas` (1,447 lines), `wps-addin/main.js` (3,560 lines), and `wps-slides-addin/main.js` (1,259 lines) each implement their own LaTeX delimiter scanning (`$...$`, `$$...$$`, `\[...\]`, `\(...\)`), escaped-dollar masking (`\$`), bare-formula heuristics, and per-item `POST /convert/snippet` loops.
- `src/bridge/server/mod.rs` enforces loopback `Host`, allowlisted `Origin`, `X-EqnTide-Token` auth, `MAX_BODY_BYTES = 16 MiB`, and `MAX_CONCURRENT_REQUESTS = 128`.
- `eqntide` already depends on `rayon = "1"` and `serde_json = "1.0"`, and preserves `#![forbid(unsafe_code)]`.

## Goals / Non-Goals

**Goals:**
- Move all shared non-DOM equation analysis and batch conversion computation into `src/service/` and `src/bridge/server/`.
- Speed up multi-equation Toggle LaTeX by replacing sequential per-snippet HTTP calls with chunked `POST /convert/snippets` requests processed in parallel via Rayon.
- Provide exact UTF-16 code-unit offsets from `POST /analyze/latex` so Word VBA, PowerPoint VBA, and WPS JavaScript consume matches directly with zero offset drift on Vietnamese diacritics or Unicode symbols.
- Establish a unified correlation (`action_id`, `session_id`, `source_app`, `operation`) and client error reporting (`POST /diagnostics/client-error`) contract that Change 2 (`error-report-export`) plugs into directly.
- Keep all legacy bridge routes (`/convert/snippet`, `/convert`, `/session/*`) 100% backward compatible for older installed add-ins.

**Non-Goals:**
- Moving live document DOM/COM mutations (Word `Range`, `InsertXML`, `UndoRecord`, font continuation, PowerPoint `TextRange`/shapes, WPS Writer/Slides APIs) into Rust.
- Touching legacy `upgrade` flows (scheduled for removal).
- Exporting error bundles to disk or adding Desktop About UI (covered by `error-report-export`).

## Decisions

### 1. Rust LaTeX Scanner with UTF-16 Offset Mapping (`POST /analyze/latex`)
- **Choice**: Implement a single pure-Rust scanner module (`src/service/latex_scan.rs`) exposed at `POST /analyze/latex`.
- **Request**: `{ text, caret_utf16: Option<usize>, mode: "delimited" | "caret" | "bare_check", max_match_len: Option<usize> }`.
- **Response**: `{ status: "ok", matches: [{ utf16_start, utf16_end, raw, latex, delimiter }], enclosing_index: Option<usize>, is_bare_latex: bool }`.
- **Rationale**: Eliminates four subtly diverging VBScript/JS regex implementations while keeping a single test suite in Rust. Computing a UTF-8-byte-to-UTF-16-code-unit offset table in one linear pass over `text` guarantees O(n) scanning with exact Word/PPT/JS indexing.
- **Alternative considered**: Keeping regexes in add-ins and only centralizing conversion. Rejected because escaped-dollar parity, bare-formula heuristics, and delimiter bounds bugs keep recurring separately across VBA and JS.

### 2. Chunked Parallel Batch Snippet Conversion (`POST /convert/snippets`)
- **Choice**: Add `POST /convert/snippets` accepting `{ action_id: Option<String>, source_app: Option<String>, operation: Option<String>, items: Vec<BatchSnippetItem> }` (capped at `MAX_BATCH_SNIPPETS = 256` items per request and existing `MAX_BODY_BYTES = 16 MiB`).
- **Execution**: Validate request bounds upfront, then map items with Rayon `par_iter()` calling `crate::service::convert_snippet` per item, collecting `Vec<BatchSnippetResult>` in input order plus `{ found, converted, skipped, errors }`.
- **Add-in chunking**: Add-ins split large selections into chunks bounded by both item count (e.g., 32–64 items) and estimated serialized payload bytes (e.g., <= 4 MiB, keeping lightweight Flat OPC compaction on `>= 16 KB` XML before sending) while tagging every chunk of the same click with one generated `action_id`.
- **Rationale**: Avoids hitting `MAX_BODY_BYTES` on documents with hundreds of OLE shapes, preserves WPS progressive DOM replacement and progress-bar updates between chunks, and yields multi-core throughput inside each chunk.
- **Alternative considered**: Sending the entire document's 4,000 shapes in one HTTP body. Rejected because it would exceed 16 MiB and block progressive UI feedback.

### 3. Compact Structured JSON Parser for Word and PowerPoint VBA
- **Choice**: Add a small, reusable JSON tokenizer/array parser helper inside `word-template/EqnTide.bas` and `powerpoint-template/EqnTide.bas` (handling nested objects/arrays, escaped quotes/backslashes, `\n`/`\r`/`\t`, and `\uXXXX` escapes) rather than relying on fragile `InStr` field scraping for array responses.
- **Rationale**: Word and PowerPoint VBA have no built-in `JSON.parse`, and `POST /analyze/latex` and `POST /convert/snippets` return JSON arrays containing XML/LaTeX strings with escaped quotes. A ~80-line cursor-based VBA parser avoids COM `ScriptControl` dependencies (which fail on 64-bit Office).
- **Alternative considered**: Custom line-delimited/non-JSON wire format for VBA. Rejected to keep one clean JSON HTTP API for all clients and easy curl/unit testing.

### 4. Unified Operation Metadata & Client Error Ingestion (`POST /diagnostics/client-error`)
- **Choice**:
  - Add optional `#[serde(default)]` fields `action_id`, `source_app`, and `operation` to `ConvertSnippetRequest`, `ConvertSnippetsRequest`, and `SessionOpenRequest` (with `SessionManager` storing `operation = "insert" | "edit"` inferred from `data.trim().is_empty()` when omitted).
  - Add `POST /diagnostics/client-error` accepting `{ action_id, session_id, source_app, operation, stage, message, context_preview }` (bounded text sizes, authenticated with `X-EqnTide-Token`).
  - Route server-side conversion/session failures and client-side error submissions through a narrow internal hook (`bridge::diagnostics_sink` / callback or log hook) that logs cleanly in Change 1 and becomes the direct entry point for Change 2's file bundle exporter.
- **Rationale**: Decouples Change 1 (protocol & compute centralization) from Change 2 (on-disk report export and Desktop About UI) so Change 1 lands cleanly and Change 2 requires zero further add-in changes.

## Risks / Trade-offs

- **[Risk] Extra HTTP round-trip for `POST /analyze/latex` on single-formula caret Toggle** → Mitigation: Loopback HTTP takes <1 ms on localhost; for single caret formulas, the latency is imperceptible compared to Word/WPS DOM operations, and for multi-formula selections the parallel `/convert/snippets` speedup outweighs it dramatically.
- **[Risk] VBA JSON parser bugs on unusual Unicode or escaped XML quotes** → Mitigation: Write thorough Rust-side JSON fixtures and validate VBA helper parsing logic with edge-case strings (`\"`, `\\`, `\u003c`, Vietnamese text, nested objects) before rebuilding `.dotm`/`.ppam`.
- **[Risk] Large Flat OPC payloads in a batch chunk exceeding 16 MiB** → Mitigation: Retain minimal bloated-part stripping (`styles.xml`, `theme/`, etc.) before chunking and cap each chunk at ~4 MiB serialized UTF-8/UTF-16 estimate; if a single item exceeds the chunk target, send it as a solo chunk.
- **[Risk] Legacy installed add-ins talking to a newer Desktop/CLI bridge** → Mitigation: All new DTO fields are `#[serde(default)]`, and existing `/convert/snippet`, `/convert`, and `/session/*` endpoints remain fully supported.

## Migration Plan

1. Implement Rust `latex_scan`, batch snippet service, extended DTOs, and authenticated routes with comprehensive unit/integration tests.
2. Refactor `wps-addin/main.js` and `wps-slides-addin/main.js` to call `/analyze/latex`, `/convert/snippets`, and `/diagnostics/client-error`.
3. Refactor `word-template/EqnTide.bas` and `powerpoint-template/EqnTide.bas`, add the VBA JSON array parser, and rebuild templates via `build_dotm.py` / `build_ppam.py`.
4. Verify backward compatibility with existing bridge tests and new parallel batch / UTF-16 scanner tests.
