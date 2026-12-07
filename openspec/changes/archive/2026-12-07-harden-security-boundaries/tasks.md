# Tasks

## 1. Parser & AST Resource Bounds (`eqntide`, `eqntide-desktop`)

- [x] 1.1 Enforce `MAX_DEPTH = 64` in `apps/desktop/src/commands.rs::validate_desktop_latex` and verify `cargo test -p eqntide-desktop commands::tests` passes with deeply nested `{...}` inputs returning a validation error instead of overflowing thread stacks
- [x] 1.2 Enforce unified `MAX_DEPTH = 64` and single-pass linear rewriting across `crates/eqntide/src/latex/extensions/` (`{...}`, `\left...\right`, `\begin...\end`, and chained `^`/`_`) and verify `cargo test -p eqntide latex::tests` passes on >64-level nested delimiters and environments in bounded time
- [x] 1.3 Add `MAX_DOCX_ENTRIES = 16_384` in `crates/eqntide/src/docx/package.rs` and `MAX_MTEF_BYTES = 4 MiB` in `crates/eqntide/src/ole.rs` (`extract_mtef_from_emf` / `extract_mtef_from_wmf`), and verify `cargo test -p eqntide docx::package::tests` and `cargo test -p eqntide ole::` pass with oversized entry-count and multi-chunk metafile regression tests
- [x] 1.4 Bound traversal depth (`MAX_DEPTH = 256`) in `crates/eqntide/src/docx/ole_xml.rs::sanitize_document_baselines` and neutralize `--` / `?>` in `crates/eqntide/src/xml/serialize.rs`, verifying `cargo test -p eqntide xml::tests` and `cargo test -p eqntide docx::ole_xml::tests` pass

## 2. Local HTTP Bridge, Single-Instance IPC & Preview Isolation (`eqntide-bridge`, `eqntide-desktop`, `eqntide-cli`)

- [x] 2.1 Reject non-loopback bind addresses (`!ip.is_loopback()`) in `crates/eqntide-bridge/src/server/mod.rs` and `apps/cli/src/cli/mod.rs`, update CLI `--host` help/README text if needed, and verify `cargo test -p eqntide-bridge` and `cargo test -p eqntide-cli` reject `0.0.0.0` / LAN bind attempts while accepting `127.0.0.1`, `[::1]`, and `localhost`
- [x] 2.2 Tighten `is_allowed_origin` in `crates/eqntide-bridge/src/server/auth.rs` to reject generic `*.live.com`, `*.microsoft.com`, and `*.kdocs.cn` origins while preserving `file://`, `wps-addon:`, loopback, `appsforoffice.microsoft.com`, `*.office.com`, `*.office365.com`, `*.officeapps.live.com`, `*.wps.cn`, and `*.wps.com`, and verify `cargo test -p eqntide-bridge origin` passes
- [x] 2.3 Enforce `MAX_SESSIONS = 128` in `crates/eqntide-bridge/src/session/mod.rs` and `session_routes.rs` (evicting expired and oldest completed/cancelled sessions before returning HTTP `503` when full), and verify `cargo test -p eqntide-bridge session` covers capacity enforcement
- [x] 2.4 Relocate session and snippet preview `.emf`/`.png`/`.pptx` files from root `std::env::temp_dir()` to a `0700` per-user `<data_local_dir>/previews` directory in `crates/eqntide-bridge/src/artifacts.rs`, `session_routes.rs`, and `session/mod.rs`, and verify `cargo test -p eqntide-bridge` passes all artifact publication and stale-sweep tests
- [x] 2.5 Switch Unix single-instance IPC in `apps/desktop/src/instance.rs` from abstract sockets to a `0700` file-backed socket (`desktop.sock`, with short-path runtime fallback if `SUN_LEN` requires it) and enforce bounded concurrent IPC reader threads (`8`) plus a `2s` read timeout, verifying `cargo test -p eqntide-desktop instance::tests` passes

## 3. Log/PII Hygiene, Launcher Paths & CI Supply Chain (`eqntide-bridge`, `eqntide`, `eqntide-desktop`, `.github/workflows/`)

- [x] 3.1 Truncate (`4,096` chars) and strip control/ANSI escape sequences in `POST /log` (`crates/eqntide-bridge/src/server/mod.rs`), remove raw user `latex` `eprintln!` output in `/session/open` (`session_routes.rs`), and verify `cargo test -p eqntide-bridge` covers `/log` sanitization
- [x] 3.2 Register `ipc.secret` with `ErrorReportRecorder` in `apps/desktop` so exported error bundles redact IPC secrets, and verify with a unit test in `cargo test -p eqntide-desktop` (and `cargo test -p eqntide diagnostics::tests`)
- [x] 3.3 Restrict `spawn_desktop_action` in `crates/eqntide-bridge/src/server/mod.rs` to verified absolute executable paths (removing bare `"eqntide-desktop"` / `"eqntide-desktop.exe"` `CWD`/`PATH` fallbacks), and verify with a unit test in `cargo test -p eqntide-bridge` that an executable placed in a temporary current working directory is not launched
- [x] 3.4 Pin all external GitHub Actions in `.github/workflows/ci.yml`, `build-native.yml`, and `release.yml` to full 40-char commit SHAs, verify `actionlint_1.7.7_linux_amd64.tar.gz` against an inline committed SHA-256 digest, pin the fallback Chocolatey NSIS version, and add an automated check in `tests/python/` verifying workflow SHA pinning via `python3 -m unittest discover -s tests/python -p "test_*.py"`

## 4. Workspace Precommit & Cross-Suite Verification

- [x] 4.1 Run workspace formatting, lint, test, doc, dependency, and add-in regression gates (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, `cargo deny --all-features --workspace --locked check advisories licenses bans sources`, and `./tests/run_all.sh --quick`) and require every command to succeed. Warnings from `cargo deny` are reported for review. All other gates must pass without warnings

The verification run passed all four `cargo deny` checks and reported 21 duplicate-version warnings and one yanked-version warning for `pin-project-lite 0.2.17`.

## 5. Source review follow-up

- [x] 5.1 Harden Unix socket and preview fallback directories before use. Cover owned directories, symlinks with unchanged targets, non-directories, foreign ownership and permission errors for both paths.
- [x] 5.2 Bound XML serializer recursion at 256. Exercise both serialization entry points with a Rust-built tree at and beyond the limit and verify well-formed output and preservation of shallow siblings.
- [x] 5.3 Count script nesting in standalone Desktop validation. Test pure and mixed chains at depths 64 and 65 and multiple independent shallow chains.
- [x] 5.4 Check session capacity before decoding or recording errors. Test a normally reportable invalid payload at full capacity (503, no bundle), available or reclaimable capacity (usual response), and concurrent admission.
- [x] 5.5 Move inline Desktop tests into `commands/tests.rs` and `instance/tests.rs`. Review `server/session_routes.rs` and `session/mod.rs` against repository size guidance and split cohesive modules where appropriate. Rerun the gates in 4.1 after these changes.

## Workflow follow-up

- Archive `harden-security-boundaries` via `/openspec-archive-change` once all tasks and verification gates pass.
