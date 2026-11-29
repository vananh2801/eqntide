# Tasks

## 1. Layout Delimiter Stretchability (Direction A)

- [x] 1.1 Track explicit `stretchy` policy on `Atom` in `src/render/layout/mod.rs` and `Layout::atoms_mo` (`src/render/layout/row.rs`), distinguishing explicit fences (`stretchy="true"` or `form="prefix" | "postfix"`), `stretchy="false"` tokens, and plain neutral delimiters while preserving `Class::Open` / `Class::Close` spacing; verify `cargo test --lib render::layout::row` passes.
- [x] 1.2 Gate `stretch_delims` in `src/render/layout/fence.rs` so plain typed/unattributed delimiters and `stretchy="false"` delimiters stay unstretched (both paired and unmatched), while preserving vertical stretching for explicit fences (`\left...\right`, OMML `<m:d>`) and lone `{` / `}` next to `<mtable>`, and trigger stretching whenever `asc`/`desc` exceeds the natural glyph reach (covering asymmetric content like `\left|\overrightarrow{AB}\right|`); add unit tests covering `\sum` + unmatched `)`, plain `(\frac{1}{2})`, `stretchy="false"`, all `\left...\right` fence families, and `\left|\overrightarrow{AB}\right|`, verifying `cargo test --lib render::layout::fence` passes.

## 2. Editor Row Continuity & Flattened Token Splitting

- [x] 2.1 Update `StopEntry::preference` / `collect_stops` in `crates/eqntide-editor/src/stops.rs` so exiting a subscript or inner slot via `ArrowRight` prefers the deepest enclosing non-fence row rather than skipping past plain `<mrow>` wrappers to `<math>`, while still exiting closed `is_fence_mrow` fences; add a regression test for `\sum\limits_{#?}^{#?} #?` -> `f(x_n` -> `ArrowRight` -> `)` and verify `cargo test -p eqntide-editor` passes.
- [x] 2.2 Update `Editor::splice` in `crates/eqntide-editor/src/editing.rs` to splice split prefix/inserted/suffix nodes directly into the parent when `parent.is_row()`, wrapping in `<mrow>` only for fixed-arity parents; update `insert_structure_splits_token_without_losing_style` and add a fixed-arity parent split test in `crates/eqntide-editor/src/tests.rs`, verifying `cargo test -p eqntide-editor` passes.

## 3. Desktop Canvas Trailing Click Resolution

- [x] 3.1 Update `App::hit_test_caret` in `desktop/src/app/canvas.rs` when `matched` is `None` (empty space to the right of the formula) to descend trailing non-fence `mrow` containers instead of jumping straight to `root`, while stopping outside trailing `is_fence_mrow` fences; add desktop canvas regression tests in `desktop/src/app/tests/canvas_input_tests.rs` covering trailing empty-space click + `)` after `\sum\limits_{#?}^{#?} f(x_n` and after `\left(x\right)`, and verify `cargo test -p eqntide-desktop` passes.

## 4. `\left` Completion & Balanced Fence Validation

- [x] 4.1 Add all `\left` fence templates to `COMMANDS` in `src/catalog/mod.rs`, prioritize them in `commands::suggestions` for `left...` prefixes, keep `Input::is_command_prefix` active on fence prefixes (while gating space blocking on `is_alphabetic_prefix`), and render `> 8` suggestions in a scrollable `draw_command_popup` list (`desktop/src/app/keyboard.rs`); verify `cargo test -p eqntide-desktop` passes including `left_command_completion_suggests_all_fences_and_places_caret_inside_slot`.
- [x] 4.2 Add `\left` / `\right` / `\middle` delimiter token and balance validation to `validate_desktop_latex` in `desktop/src/commands.rs`, plus layout height parity tests across all `\left...\right` fence families in `src/render/layout/fence.rs`; verify `commands::tests`, `session_tests`, and `fence::tests` pass.

## 5. Workspace & Pre-Commit Verification

- [x] 5.1 Run all workspace quality checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and inspect visual sheets (`cargo test --test export_verification -- --nocapture`) to confirm zero warnings and intact layout parity.
