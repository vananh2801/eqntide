---
name: eqntide-precommit
description: Review and clean up modified code against EqnTide coding conventions before committing. Use when the user asks to check, clean up, lint, review, or prepare code changes for commit.
---

# EqnTide Pre-Commit Code Review & Cleanup

Apply these checks to modified files before committing. Work from `git status --short` and `git diff` first so edits stay scoped to the change.

## 1. Diff-First Scope

1. Inspect `git status --short` and `git diff` to list all new or modified files.
2. Check only touched files and directly affected callers/tests; avoid unrelated refactors.
3. Verify any new file, directory, or helper against `docs/EXTENSION_MAP.md` (prefer extending existing single-owner registries over duplicating logic) and check `docs/DECISIONS.md` to ensure no recorded constraint is accidentally broken — updating, adding (1–3 lines), or removing entries in `docs/DECISIONS.md` if a battle-tested decision changed.
4. For broader architectural context, consult `docs/CODING_CONVENTIONS.md` only if needed.

## 2. Module Layout & Visibility

- **Memory safety:** Preserve `#![forbid(unsafe_code)]` at crate roots (`crates/eqntide/src/lib.rs`, `crates/eqntide-editor/src/lib.rs`, `apps/desktop/src/main.rs`, `apps/cli/src/main.rs`, `crates/eqntide-bridge/src/lib.rs`). Never introduce `unsafe`.
- **Minimal visibility:** Keep crate-root `pub` APIs narrow; prefer `pub(super)` or `pub(crate)` for internal sharing.
- **Standard Rust modules:** Use `mod.rs` or directory modules cleanly; never use `#[path = "..."]`.
- **File size & test hygiene:** Split non-test `.rs` files exceeding ~600–800 lines into cohesive submodules; keep new test suites focused (<400 lines) in `tests.rs` or a sibling `tests/*.rs` file instead of appending to legacy multi-thousand-line test files.
- **Desktop `app/` boundary:** Keep shared `App` fields grouped by subsystem in `apps/desktop/src/app/mod.rs` and subsystem `impl App` methods in their matching submodule.

## 3. Top-Down 7-Layer Declaration Order (Non-Test `.rs` Files)

1. `//!` module summary (plus an ASCII flow diagram on major orchestration/pipeline modules)
2. `#![...]` crate attributes (roots only), `mod` declarations, and `use` imports
3. `const` & `type` (`pub` -> `pub(crate)`/`pub(super)` -> private)
4. Exported/shared `struct`, `enum`, `trait` + `impl` blocks (constructors -> `is_`/`has_`/`can_` predicates -> mutations/UI draw) + module-level shared functions
5. Private `struct` / `enum` definitions + `impl` blocks
6. Private helper functions (orchestrators first, leaf utilities below)
7. `#[cfg(test)] mod tests` / `mod tests;` at the bottom

## 4. Naming & Documentation

- **Method prefixes:**
  - Boolean predicates: `is_*`, `has_*`, `can_*`, `should_*`
  - Conversions: `as_*` (cheap borrow), `to_*` (new allocation), `into_*` / `from_*`
  - UI/render/handlers: verb-first (`draw_*`, `handle_*`, `process_*`, `sync_*`, `hit_test_*`, `render_*`, `rasterize_*`, `sanitize_*`, `resolve_*`)
- **No single-letter locals or closure params** (`a`, `b`, `c`, `d`, `e`, `f`, `n`, `p`, `r`, `s`, `t`, `w`, `z`, etc.).
  - Permitted exceptions only: loop indices (`i`, `j`, `k`), 2D coordinates (`x`, `y`), RGBA channels (`r`, `g`, `b`, `a`), texture UVs (`u`, `v`).
- **Avoid test helper shadowing:** In `apps/desktop/src/app/tests/*.rs`, initialize via `let mut app = crate::app::tests::helpers::app();`.
- **English comments & docs:** All `//!`, `///`, and `//` comments must be concise English. Document all `pub`, `pub(crate)`, and `pub(super)` types, variants, constants, key fields, and core functions.
- **Clean intra-doc links:** Never link `[...]` from a `pub` item's docstring to a private or `pub(super)` item (use plain backticks instead); disambiguate module vs. function collisions (`crate::fn()` vs `mod@crate::mod`).

## 5. Safety & Test Invariants

- **Atomic file writes:** Stage `.docx`, `settings.json`, or managed assets into a `tempfile` inside the same parent directory and commit via `persist` / `persist_noclobber`.
- **UI & worker boundaries:** Background threads in `apps/desktop/` report only via `EventSender<Event>`; batch/conversion jobs honor cancellation flags (`AtomicBool`).
- **Isolated tests:** Filesystem tests must use `tempfile::tempdir()` and leave zero artifacts outside temporary directories.

## 6. Tiered Pre-Commit Verification Gate

Use the unified verification runner from the repository root so local checks stay fast and aligned with CI:

```bash
# Routine commits (diff-scoped crates, fmt, clippy, tests + matching Python/WPS/locale/icon/workspace checks)
python3 scripts/checks/verify.py --fast

# Add --doc when public Rust items or docstrings changed
python3 scripts/checks/verify.py --fast --doc

# Cross-cutting merges or release prep (full workspace + rustdoc + cargo-deny + all sync/Python/WPS checks)
python3 scripts/checks/verify.py --full
```

Additional rebuild/check steps when matching files changed:
- `addins/word/`, `addins/powerpoint/`, or `addins/shared/`: rebuild the affected `.dotm`/`.ppam` with `python3 addins/word/build_dotm.py` / `python3 addins/powerpoint/build_ppam.py` after VBA, builder, shared helper, or embedded Ribbon/icon changes (`--ui-only` is insufficient for VBA changes); install `addins/shared/test-requirements.txt` before running Python tests.
- `locales/` or `addins/shared/` source edits: run `python3 scripts/sync_addin_locales.py` / `python3 scripts/sync_addin_shared.py` before committing so `--check` passes.
- `render/`, `omml/`, `mtef/`, or `catalog/` visual/layout edits: run `./tests/run_all.sh --visual` (or `cargo test -p eqntide --test export_verification --locked -- --ignored --nocapture`) when visual inspection is needed.
- `.github/workflows/*.yml`: validate YAML syntax and run `python3 -m unittest tests/python/test_workflow_security.py`.
