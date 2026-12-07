# Proposal

## Why

A code-level security audit of EqnTide identified remaining denial-of-service, local multi-user isolation, cross-origin exposure, log/PII hygiene, and CI supply-chain gaps across the LaTeX/DOCX/metafile parsers, local HTTP bridge, desktop single-instance IPC, and GitHub Actions workflows. Closing all three groups now hardens the parser, bridge/IPC, and release pipeline before crafted documents, untrusted local processes, or mutable third-party CI tags can cause crashes, memory exhaustion, or supply-chain compromise.

## What Changes

- **Parser & AST resource bounds (`eqntide`, `eqntide-desktop`):**
  - Enforce a unified recursion and nesting depth cap (`MAX_DEPTH = 64`) across desktop LaTeX validation (`validate_desktop_latex`), LaTeX extension scanning, and `ScriptRewriter` (`{...}`, `\left...\right`, `\begin{...}...\end{...}`, and chained `^`/`_` scripts), eliminating stack overflows and `O(N^2)` nested-delimiter rescans before `latex2mathml`.
  - Enforce a maximum ZIP central-directory entry count (`MAX_DOCX_ENTRIES = 16_384`) before pre-allocating package entry tables and cap cumulative `AppsMFCC` MTEF extraction buffers (`MAX_MTEF_BYTES = 4 MiB`) in EMF and WMF parsers.
  - Bound XML traversal depth during baseline sanitization and serialization and sanitize `--` in XML comments and `?>` in XML processing instructions during serialization.
- **Local HTTP bridge, single-instance IPC & preview isolation (`eqntide-bridge`, `eqntide-desktop`, `eqntide-cli`):**
  - **BREAKING** (for non-loopback `--host` misuse): Reject non-loopback bind addresses (`!ip.is_loopback()`) in `start_bridge_server` and `eqntide-cli --server` so plaintext HTTP bridge tokens and endpoints are never exposed on LAN interfaces where `Host:` headers can be spoofed.
  - Tighten `is_allowed_origin` to retain `file://`, `wps-addon:`, loopback origins, `appsforoffice.microsoft.com`, `*.office.com`, `*.office365.com`, `*.officeapps.live.com`, `*.wps.cn`, and `*.wps.com` while removing overly broad `*.live.com`, `*.microsoft.com`, and `*.kdocs.cn` wildcards.
  - Enforce a bounded session table (`MAX_SESSIONS = 128`) in `SessionManager`, evicting expired or oldest completed/cancelled sessions first and returning HTTP `503` when active waiting sessions reach capacity.
  - Switch Unix desktop single-instance IPC from world-reachable abstract namespace sockets to a `0700`-directory file socket (`<data_local_dir>/desktop.sock`), retaining Windows named pipes, and enforce bounded concurrent IPC reader workers (`8`) plus a `2s` per-connection read timeout.
  - Relocate session and snippet `.emf`/`.png`/`.pptx` preview files from shared root `/tmp` into a private per-user preview directory (`<data_local_dir>/previews`, `0700` on Unix) with safe fallback.
- **Log/PII hygiene, binary launch paths & CI supply-chain pinning (`eqntide-bridge`, `eqntide`, `eqntide-desktop`, `.github/workflows/`):**
  - Truncate (`4 KiB`) and strip control/ANSI escape characters on `POST /log`, stop printing raw user equation `latex` strings to `stderr` during `/session/open`, and register the desktop `ipc.secret` with `ErrorReportRecorder` so exported bundles scrub IPC secrets alongside `bridge.token`.
  - Restrict `spawn_desktop_action` to verified absolute executable paths (`EQNTIDE_DESKTOP_BIN`, sibling of `current_exe()`, or standard OS install locations), removing bare `"eqntide-desktop"` / `"eqntide-desktop.exe"` `CWD`/`PATH` fallbacks.
  - Pin all GitHub Actions in `ci.yml`, `build-native.yml`, and `release.yml` to full 40-character commit SHAs, verify `actionlint` against a repository-pinned SHA-256 digest instead of an unauthenticated remote checksum file, and pin the fallback Chocolatey NSIS package version on Windows builds.

## Capabilities

### New Capabilities
- `ci-supply-chain-security`: Enforces immutable commit-SHA pinning for GitHub Actions, repository-pinned cryptographic digests for downloaded CI tools, and explicit version pinning for fallback package-manager installs across CI and release workflows.

### Modified Capabilities
- `bridge-and-parser-security`: Adds unified LaTeX/XML recursion and linear-scan bounds, DOCX entry-count and WMF/EMF MTEF byte caps, loopback-only bridge socket binding, narrowed CORS `Origin` allowlist, `MAX_SESSIONS` cap, Unix file-socket `0700` single-instance IPC with worker/timeout bounds, private per-user preview artifact storage, absolute-only desktop launcher paths, and `/log` + `stderr` sanitization.
- `error-report-export`: Requires desktop single-instance `ipc.secret` values to be registered and redacted from exported error report bundles alongside `bridge.token`.

## Impact

- **Crates & Apps:** `crates/eqntide` (`latex/`, `docx/package.rs`, `docx/ole_xml.rs`, `ole.rs`, `xml/serialize.rs`), `crates/eqntide-bridge` (`server/`, `session/`, `artifacts.rs`), `apps/desktop` (`commands.rs`, `instance.rs`, `app/`), `apps/cli` (`cli/mod.rs`).
- **Office / WPS Add-ins:** Zero protocol breaking changes for Word `.dotm`, PowerPoint `.ppam`, WPS Writer, and WPS Presentation add-ins (all consume dynamic `emf_path`/`png_path` fields and authorized loopback/`file://`/`wps-addon:` origins).
- **CI / Workflows:** `.github/workflows/ci.yml`, `.github/workflows/build-native.yml`, `.github/workflows/release.yml`.
