# Repository Agent Instructions (EqnTide)

Workspace crates: `eqntide` (`crates/eqntide/`), `eqntide-editor` (`crates/eqntide-editor/`), `eqntide-desktop` (`apps/desktop/`), `eqntide-cli` (`apps/cli/`), and `eqntide-bridge` (`crates/eqntide-bridge/`).

## Always-On Code Rules

- Preserve `#![forbid(unsafe_code)]` at crate roots (`crates/eqntide/src/lib.rs`, `crates/eqntide-editor/src/lib.rs`, `apps/desktop/src/main.rs`, `apps/cli/src/main.rs`, `crates/eqntide-bridge/src/lib.rs`).
- Consult `docs/EXTENSION_MAP.md` and `docs/DECISIONS.md` before creating new files, directories, registries, helpers, or changing established UI/UX/host behaviors; extend existing single-owner hook points and avoid repeating rejected approaches.
- Keep `docs/DECISIONS.md` current: add (1–3 lines), update in place, or remove entries whenever a battle-tested constraint is discovered, intentionally superseded, or retired.
- Keep `pub` APIs narrow (`pub(super)` / `pub(crate)` for internals), use standard Rust modules (never `#[path = "..."]`), split oversized files, and keep new test suites focused (<400 lines) rather than appending to legacy >1,500-line test files.
- Follow the 7-layer top-down order in non-test `.rs` files (`//!` -> imports -> `const`/`type` -> shared types/APIs -> private types -> private helpers -> `#[cfg(test)] mod tests`).
- Never use single-letter local variables or closure parameters (except `i`/`j`/`k`, `x`/`y`, `r`/`g`/`b`/`a`, `u`/`v`).
- Write all `//!`, `///`, and `//` comments in concise English, and avoid `[...]` intra-doc links from `pub` items to private/`pub(super)` items.
- Use `tempfile` in the same parent directory for atomic file writes and `tempfile::tempdir()` in filesystem tests.
- Never search `openspec/changes/archive/` during routine work; use the consolidated domain specs under `openspec/specs/`.

## Required Skills & Workflows

- **Before finishing code edits or committing:** Read and follow `.agents/skills/eqntide-precommit/SKILL.md`. Use crate-scoped tests during iteration, run `python3 scripts/checks/verify.py --fast` before routine commits (add `--doc` when changing `pub` APIs/docstrings), and run `python3 scripts/checks/verify.py --full` before release or cross-cutting merges.
- **When bumping versions, packaging locally, or preparing a release/beta:** Read and follow `.agents/skills/eqntide-release/SKILL.md`. Keep one clean `X.Y.Z` version in root `[workspace.package].version`; every member must declare `version.workspace = true` (`vX.Y.Z` tag = stable; `vX.Y.Z-beta.1` tag = prerelease). Run `python3 scripts/packaging/clean_build.py` when bumping versions to clear stale workspace artifacts without wiping third-party build cache.

See `docs/EXTENSION_MAP.md`, `docs/DECISIONS.md`, `docs/CODING_CONVENTIONS.md`, and `docs/TESTING.md` for extension points, recorded decisions, conventions, and test commands.
