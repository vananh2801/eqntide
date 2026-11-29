# Tasks

## 1. Catalog Matrix Template Normalization

- [x] 1.1 Update `eqntide::catalog::matrix(rows, columns, fence)` in `src/catalog/mod.rs` to remove the `alignment` parameter, set `columnalign="left"` only when `fence` is `"left-brace"` or `"left-bracket"`, omit `columnalign` for all matrix delimiters (`"none"`, `"parentheses"`, `"brackets"`, `"braces"`, `"bars"`, `"double-bars"`), and update its doc comment and unit tests in `src/catalog/tests.rs` (including multi-column left-delimited `aligned` and unattributed `matrix` LaTeX assertions); verify with `cargo test -p eqntide catalog::tests --locked`.

## 2. Custom Matrix Modal Simplification

- [x] 2.1 Remove `alignment` from `MatrixDialog` in `desktop/src/app/mod.rs`, update `insert_custom_matrix` and `draw_matrix_dialog` in `desktop/src/app/dialogs.rs` to remove the `Alignment` label and `matrix-alignment` `ComboBox` and update `tab_ids` to `[rows_id, cols_id, fence_id, insert_id, cancel_id]`, and update dialog tests in `desktop/src/app/tests/canvas_input_tests.rs` and `desktop/src/app/tests/layout_theme_tests.rs` (verifying `\begin{matrix}` output for matrix fences, `\begin{aligned}` with `&`-separated columns for multi-column `left-brace`/`left-bracket`, and `Tab` focus cycling across the 5 remaining controls); verify with `cargo test -p eqntide-desktop custom_matrix --locked`.

## 3. Palette Matrix Tool Block Row Heights

- [x] 3.1 Update `MATRIX_CUSTOM_BUTTON_HEIGHT` and `MATRIX_ACTION_BUTTON_HEIGHT` in `desktop/src/app/palette_ribbon.rs` so `Custom` and `+ row`/`− row`/`+ col`/`− col` all share `PALETTE_BUTTON_SIZE.y` (`32.0`) aligned with the 3-row palette grid, remove the `dots` icon from `Custom` so it renders as a plain text button, and update layout assertions in `desktop/src/app/tests/palette_tests.rs` and `desktop/src/app/tests/layout_theme_tests.rs` to assert equal `32px` row heights, row alignment with neighboring palette tiles, and absence of the `dots` icon; verify with `cargo test -p eqntide-desktop palette --locked`.

## 4. Workspace Verification

- [x] 4.1 Run all EqnTide pre-commit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm zero warnings or failures.
