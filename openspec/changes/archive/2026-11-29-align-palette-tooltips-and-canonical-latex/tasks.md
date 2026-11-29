# Tasks

## 1. Core LaTeX Parsing & Canonical Serialization

- [x] 1.1 Add `form="prefix"` and `form="postfix"` to `Vmatrix`/`Bmatrix` stretchy delimiters in `src/service/latex_extensions.rs`, parse `\begin{cases}...\end{cases}` and `\begin{aligned}...\end{aligned}` natively with `columnalign="left"` (removing the `.replace` rewrites in `src/service/mod.rs`), serialize all-left-aligned `<mtable>` constructs via `\begin{aligned}...\end{aligned}` in `src/mathml_to_latex.rs`, and verify `\begin{Vmatrix}...\end{Vmatrix}`, `\begin{cases}...\end{cases}`, and 1-column/multi-column `\begin{aligned}...\end{aligned}` systems roundtrip cleanly.
- [x] 1.2 Update `map_accent` in `src/mathml_to_latex.rs` to serialize `^`, `~`, `→`, and `⏜` as `\widehat`, `\widetilde`, `\overrightarrow`, and `\wideparen`, and update `format_multiscripts` to serialize `′` inside `<mmultiscripts>` prescript slots as `\prime` while keeping right-hand `'`, `''`, `'''` unchanged; verify via updated tests in `src/mathml_to_latex.rs`, `src/service/tests.rs`, and `src/catalog/tests.rs`.
- [x] 1.3 Support parsing `\xrightarrow[below]{above}` and `\xleftarrow[below]{above}` natively in `src/service/latex_extensions.rs` (and expose them in `catalog::COMMANDS`), normalizing into canonical `<mover>`/`<munder>`/`<munderover>` labeled arrows so `to_latex` consistently emits `\overset`/`\underset`.

## 2. Catalog Deduplication, Tooltip Mapping & Icon Atlas

- [x] 2.1 Remove duplicate `("hat", "Embellishments", ...)` and `("tilde", "Embellishments", ...)` entries from `templates` in `src/catalog/mod.rs` (retaining `hat` and `tilde` in `commands`) and update `Embellishments` subgroup ordering in `desktop/src/palette.rs`; verify `cargo test -p eqntide catalog` passes.
- [x] 2.2 Run `python3 scripts/generate_palette_icons.py` to remove the obsolete `hat` and `tilde` SVGs and rebuild `assets/icons/generated/palette-atlas/`, then verify `python3 scripts/generate_palette_icons.py --check` exits 0.
- [x] 2.3 Add `tooltip_source(source: &str) -> Cow<'static, str>` in `src/catalog/mod.rs` (re-exported in `desktop/src/palette.rs`) returning canonical exported LaTeX with `#?` slots preserved (emitting `\left\{ \begin{aligned}...\end{aligned}\right.` and `\left[ \begin{aligned}...\end{aligned}\right.` for `cases` and left-aligned systems, and keeping `\bot` untouched), plus a unit test in `src/catalog/tests.rs` verifying every `ENTRIES` tooltip matches `to_latex()` output (modulo documented empty-slot braces and `\bot`).

## 3. Desktop UI Tooltip & Regression Alignment

- [x] 3.1 Update `draw_palette_tile` in `desktop/src/app/palette_ribbon.rs` (and shortcut row display in `desktop/src/app/shortcuts_ui.rs`) to display `palette::tooltip_source(source)` while keeping `source` unchanged as the atlas/shortcut/MRU key; verify with desktop palette and shortcut tests in `desktop/src/app/tests/palette_tests.rs` and `shortcut_tests.rs`.
- [x] 3.2 Update accent assertions in `desktop/src/app/tests/canvas_input_tests.rs` (e.g., `\hat{#?}` expectations where `to_latex()` now emits `\widehat`) and add a regression test asserting palette hover tooltips match `self.latex` after clicking representative canonicalized tiles (`pmatrix`, `Vmatrix`, `cases`, `system-brace-two`, `system-bracket-two`, `bra-ket`, `widehat`, `overrightarrow`, `overbrace-label`, `degree`, `prime`, `lim`, stacked `sum`).

## 4. Workspace Verification

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, and `python3 scripts/generate_palette_icons.py --check`, confirming zero warnings or failures.
