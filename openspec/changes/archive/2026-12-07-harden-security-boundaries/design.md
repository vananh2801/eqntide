# Design

## Context

See `proposal.md` for motivation and scope across the three security hardening groups. EqnTide spans five Rust crates (`eqntide`, `eqntide-editor`, `eqntide-bridge`, `eqntide-cli`, `eqntide-desktop`), VBA add-ins for Word/PowerPoint, WPS Office JavaScript add-ins for Writer/Presentation, and Linux/Windows packaging workflows. All workspace crates enforce `#![forbid(unsafe_code)]`, so hardening must use safe Rust primitives, standard library networking/filesystem APIs, and cross-platform `interprocess` / `tempfile` / `tiny_http` capabilities without breaking existing add-in protocols.

## Goals / Non-Goals

**Goals:**
- Guarantee bounded stack usage (`<= 64` LaTeX levels, `<= 256` XML levels) and linear-time delimiter preprocessing across all untrusted equation/document entry points.
- Prevent cross-user socket/temp collisions on multi-user Linux systems while preserving Windows Named Pipe and `%LOCALAPPDATA%` behavior.
- Maintain 100% protocol compatibility with shipped Word `.dotm`, PowerPoint `.ppam`, WPS Writer, and WPS Presentation add-ins.
- Eliminate mutable third-party GitHub Action references in CI and release pipelines.

**Non-Goals:**
- Adding TLS or remote network authentication to `eqntide-bridge` (the bridge is strictly a single-machine loopback IPC service).
- Modifying binary MathType CFB/MTEF or OOXML output layouts.
- Introducing new external Rust dependencies.

## Decisions

### 1. Single-pass depth-bounded LaTeX validation and script rewriting
- **Choice:** Thread an explicit `depth: usize` counter capped at `MAX_DEPTH = 64` through `apps/desktop/src/commands.rs::validate_desktop_latex`, `crates/eqntide/src/latex/extensions/mod.rs`, and `ScriptRewriter` (`scripts.rs`), counting `{...}`, `\left...\right`, `\begin{...}...\end{...}`, and chained `^`/`_` script attachments before passing normalized source to `latex2mathml`. Refactor `ScriptRewriter::read_left_right` and `read_begin_end` to rewrite inline in one forward pass rather than slicing inner bodies and rescanning from byte `0` at every nesting level.
- **Why over alternatives:** Catching panics cannot catch stack overflows (which abort the process via guard-page SIGSEGV/STATUS_STACK_OVERFLOW), and growing thread stack sizes only shifts the constant factor while leaving `O(N^2)` CPU behavior intact.

### 2. Pre-allocation and cumulative stream bounds in `docx::Package` and `ole` metafile readers
- **Choice:** Define `MAX_DOCX_ENTRIES: usize = 16_384` in `crates/eqntide/src/docx/package.rs` and check `archive.len() > MAX_DOCX_ENTRIES` before `Vec::with_capacity(archive.len())` in both `Package::read` and `Package::open`. Define `MAX_MTEF_BYTES: usize = 4 * 1024 * 1024` in `crates/eqntide/src/ole.rs` and abort `extract_mtef_from_emf` / `extract_mtef_from_wmf` if `payload.len().saturating_add(take.len()) > MAX_MTEF_BYTES`.
- **Why over alternatives:** `16,384` entries accommodates `.docx` documents with thousands of embedded OLE + preview image pairs (~2 parts per equation) while capping central-directory metadata memory to a few megabytes; `4 MiB` matches realistic upper bounds below the ~7 MiB CFB v3 header DIFAT ceiling.

### 3. XML DOM depth cap and comment/PI sanitizer
- **Choice:** Pass a bounded `depth` counter (`MAX_DEPTH = 256`) into `XmlSerializer::write_element` from both serialization entry points and into `sanitize_document_baselines` (`ole_xml.rs`), and sanitize `Node::Comment` (replacing `--` or trailing `-`) and `Node::Pi` (replacing `?>`) in `crates/eqntide/src/xml/serialize.rs`.
- **Why over alternatives:** Matches `XmlParser`'s existing `MAX_DEPTH = 256` invariant even for programmatically constructed trees and closes XML comment/PI breakout vectors at the serializer boundary.

### 4. Loopback-only bridge bind guard & narrowed `Origin` allowlist
- **Choice:** Resolve the requested `addr` via `std::net::ToSocketAddrs` in `start_bridge_server_with_token` before `Server::http(addr)`, rejecting the address if no resolved `SocketAddr` exists or if any resolved `SocketAddr::ip()` fails `!ip.is_loopback()`. In `is_allowed_origin`, keep `file://`, `wps-addon:`, loopback HTTP/HTTPS, `appsforoffice.microsoft.com`, `*.office.com`, `*.office365.com`, `*.officeapps.live.com`, `*.wps.cn`, and `*.wps.com`, removing generic `*.live.com`, `*.microsoft.com`, and `*.kdocs.cn`.
- **Why over alternatives:** Resolving before bind validates both literal IPs (`0.0.0.0`, `192.168.x.x`) and hostnames (`localhost` vs external DNS names). Keeping `file://` and `wps-addon:` preserves WPS Desktop WebView add-ins (which load `jsaddons/EqnTide_1.0.0/index.html` from disk and authenticate with `X-EqnTide-Token`).

### 5. Bounded `SessionManager` capacity and private per-user preview directory
- **Choice:** Enforce `MAX_SESSIONS: usize = 128` in `SessionManager`. On session creation, first run `cleanup_stale(SESSION_MAX_AGE)`; if `sessions.len() >= MAX_SESSIONS`, evict the oldest `Ready` or `Cancelled` session; if all `128` slots are actively `Waiting`, return an error mapped to HTTP `503`. Store session and snippet preview artifacts under `<data_local_dir>/previews` (created with `0700` permissions on Unix, falling back to a `0700` per-UID directory only when `data_local_dir` is unavailable) instead of `std::env::temp_dir()`.
- **Why over alternatives:** Word, PowerPoint, WPS Writer, and WPS Slides add-ins already read exact `emf_path`/`png_path`/`pptx_path` strings from bridge JSON responses without assuming `/tmp`, so isolating previews in `<data_local_dir>/previews` avoids shared `/tmp` namespace collisions and expensive `/tmp` directory scans.

### 6. Platform-appropriate single-instance IPC (`GenericFilePath` on Unix, `GenericNamespaced` on Windows)
- **Choice:** On `#[cfg(unix)]`, bind the `interprocess` local socket as a filesystem socket `<primary_dir>/desktop.sock` using `GenericFilePath` inside the `0700` per-user directory (cleaning up stale socket files only while holding the exclusive `desktop.lock` flock). Keep `GenericNamespaced` named pipes on `#[cfg(windows)]`. Guard incoming reader threads in `instance.rs` with an `AtomicUsize` cap (`MAX_IPC_CONCURRENT = 8`) and apply a `2s` socket read timeout where supported by the underlying stream.
- **Why over alternatives:** Linux `GenericNamespaced` uses abstract namespace sockets (`\0...`), which bypass filesystem `0700` permissions and allow any local UID in the network namespace to connect. A filesystem socket inside the `0700` directory enforces kernel DAC permissions before `accept()` even wakes the process.

### 7. Log/stderr hygiene, `ipc.secret` redaction, absolute launcher paths & SHA-pinned CI
- **Choice:**
  - Sanitize `POST /log` payloads (truncate to `4,096` chars; replace control chars `< 0x20` except `\t` and `0x7F` / ESC `\x1b` with spaces/escapes) and replace raw `latex` `eprintln!` in `/session/open` with metadata-only logging.
  - Register the loaded/generated `ipc.secret` string on `App`'s `ErrorReportRecorder` (and hosted bridge recorder) at desktop startup.
  - Restrict `spawn_desktop_action` candidates to verified existing absolute paths (`EQNTIDE_DESKTOP_BIN` if `is_absolute()`, `current_exe().parent()` siblings, `/usr/bin/eqntide-desktop` on Unix, `%LOCALAPPDATA%\Programs\EqnTide\eqntide-desktop.exe` on Windows).
  - Pin every external GitHub Action in `.github/workflows/*.yml` to its full 40-char commit SHA with `# vX.Y.Z` trailing comments, verify `actionlint_1.7.7_linux_amd64.tar.gz` against its hardcoded SHA-256 hash directly via `echo "<sha256>  $archive" | sha256sum --check`, Pin NSIS fallback version in `build-native.yml`, and extend `scripts/checks/` (or Python packaging tests) to assert SHA pinning across workflow files.

For Unix socket and preview fallbacks, open the directory with `O_DIRECTORY | O_NOFOLLOW`, then check ownership and set permissions through that same descriptor. Reject symlinks, non-directories and foreign ownership, and propagate errors enforcing mode `0700`. Preserve `#![forbid(unsafe_code)]`.

After authentication and request-size checks, check for reclaimable session capacity before payload decoding and error-report recording. Keep the final capacity check under the insertion lock so simultaneous opens cannot exceed the limit.

## Risks / Trade-offs

- **[Risk] Unix domain socket path length limit (`SUN_LEN` ~104-108 bytes) when `XDG_DATA_HOME` is deeply nested** -> Mitigation: Check path byte length of `<primary_dir>/desktop.sock`; if it exceeds `96` bytes (e.g., deeply nested test tempdirs), fall back to `$XDG_RUNTIME_DIR/eqntide/desktop.sock` (`0700`).
- **[Risk] Upgrading while an older desktop instance is listening on the legacy endpoint name** -> Mitigation: Secondary launch reads `desktop.endpoint`, which stores the active endpoint path/name written by whichever primary holds `desktop.lock`; after closing EqnTide once, the new instance cleanly binds `desktop.sock`.
- **[Risk] SHA-pinned `dtolnay/rust-toolchain` commit vs `@stable` tag** -> Mitigation: `dtolnay/rust-toolchain` resolves the latest stable rustup toolchain dynamically via `toolchain: stable` input even when the action repository itself is pinned to an immutable commit SHA, preserving up-to-date Rust compiler versions without mutable action-code execution.

## Migration Plan

1. Implement parser bounds (`eqntide`, `eqntide-desktop`) with unit tests for deep `{...}`, `\left...\right`, `\begin...\end`, ZIP entry count, and metafile MTEF caps.
2. Implement bridge/IPC/preview/log/launcher hardening (`eqntide-bridge`, `eqntide-desktop`, `eqntide-cli`) and update bridge/IPC unit tests.
3. Update `.github/workflows/*.yml` with verified 40-char commit SHAs and inline `actionlint` SHA-256 digest, plus an automated workflow check test.
4. Run full precommit verification (`cargo fmt`, `cargo clippy`, `cargo test`, `cargo doc`, Python & WPS Node suites). No user configuration migration is required.
