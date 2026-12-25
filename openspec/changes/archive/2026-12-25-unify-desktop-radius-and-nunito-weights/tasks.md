# Tasks

## 1. Curate Nunito Font Assets and Attribution

- [x] 1.1 Keep `assets/fonts/Nunito/` containing only `Nunito-Regular.ttf`, `Nunito-Medium.ttf`, `Nunito-Bold.ttf`, and `OFL.txt`, with no `Nunito-SemiBold.ttf` or `assets/fonts/Inter-4.1/` directory; verify with `find assets/fonts -maxdepth 3 | sort`.
- [x] 1.2 Update `NOTICE` and `tests/python/test_native_integration.py` to credit and verify `Nunito-Regular.ttf`, `Nunito-Medium.ttf`, `Nunito-Bold.ttf`, and `OFL.txt` (with `README.md`, `docs/TESTING.md`, `apps/desktop/src/theme/icons.rs`, SVG builders, and generated SVGs kept on `Nunito`); verify `python3 -m unittest tests/python/test_native_integration.py` and `python3 scripts/assets/generate_palette_icons.py --check` pass.

## 2. Implement Two-Weight Nunito UI Typography (`Regular` + `Medium`)

- [x] 2.1 Register `Nunito-Regular.ttf` and `Nunito-Medium.ttf` in `apps/desktop/src/app/gpu.rs::register_fonts` under `FontFamily::Proportional` and `ui-medium` (each falling back to `STIXTwoText-Regular` and `STIXTwoMath-Regular`, keeping `JetBrainsMonoNL-Regular` for `Monospace`), and expose `ui_medium_family()`, `section_heading_text()`, and `strong_text()` plus updated `style.text_styles` (`Heading` 18px Medium, `Button` 13px Regular, `Body` 13px Regular, `Small` 11.5px Regular, `Monospace` 13px) in `apps/desktop/src/theme.rs`; verify `cargo test -p eqntide-desktop theme::tests` passes with new assertions covering all families, fallback chains, and text styles.
- [x] 2.2 Update card section headings (`apps/desktop/src/ui/cards.rs`, `apps/desktop/src/app/preferences/{appearance,background,shortcuts/view}.rs`, `apps/desktop/src/app/about/{mod,updates}.rs`) and emphasized labels (`apps/desktop/src/app/batch/rows.rs`, `apps/desktop/src/app/about/updates.rs`, `apps/desktop/src/dialog/ui.rs`) to use `theme::section_heading_text` and `theme::strong_text` (`Nunito Medium`) instead of color-only `.strong()`; verify `cargo test -p eqntide-desktop layout_theme_tests` and `cargo test -p eqntide-desktop batch_settings_tests` pass across minimum window bounds (`210px` sidebar, `1058x570` window) and locales.

## 3. Unify Five-Tier Technical Corner-Radius Scale

- [x] 3.1 Define the five semantic radius constants and `CornerRadius` tokens (`RADIUS_MICRO = 2`, `RADIUS_COMPACT = 4`, `RADIUS_CONTROL = 6`, `RADIUS_SURFACE = 8`, `RADIUS_MODAL = 10`) in `apps/desktop/src/theme.rs` and update unit tests in `theme.rs` to verify global style radius defaults; verify `cargo test -p eqntide-desktop theme::tests` passes.
- [x] 3.2 Apply the five-tier tokens across all desktop surfaces, modals, popups, and controls:
  - `10px` (`MODAL`): `apps/desktop/src/ui/modal/frame.rs::modal_frame` (and update its unit test).
  - `8px` (`SURFACE`): upgrade the LaTeX source box in `apps/desktop/src/app/canvas/painting.rs` to match Equation canvas, keeping cards, popup frames, Batch drop overlay, and About logo at `8px`.
  - `6px` (`CONTROL`): keep standard `28–34px` buttons/triggers/inputs, palette tiles, sidebar rows, thumbnails, Batch row hover, footer Pin drop target, and Shortcuts inner list containers at `6px`.
  - `4px` (`COMPACT`): update `accent_checkbox` (`ui/controls.rs`), `compact_button` (`ui/buttons.rs`), Batch `24×24` icon hover/focus squares (`app/batch/rows.rs`), dropdown/save option rows (`ui/dropdown.rs`), Pinned Formulas rows and drag highlight (`app/pins/popup.rs`), `\command` completion rows (`app/keyboard/completion.rs`), shortcut keycap pills (`app/preferences/shortcuts/view.rs`), and the caret `Math`/`Text` mode pill (`app/canvas/mode_popup.rs`).
  - `2px` (`MICRO`): route canvas overlays (`app/canvas/painting.rs`) and the custom copy icon (`dialog/ui.rs`) through `MICRO_CORNER_RADIUS`.
  Verify updated assertions in `layout_theme_tests`, `dropdown_tests`, `standalone_save_tests`, `batch_settings_tests`, `shortcut_tests`, `pins::tests`, and `ui::modal::frame::tests` all pass.

## 4. End-to-End Verification

- [x] 4.1 Run full workspace formatting, lint, test, doc, Python, workspace, SVG, and OpenSpec checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, `python3 -m unittest tests/python/test_native_integration.py`, `python3 scripts/checks/check_workspace.py`, `python3 scripts/assets/generate_palette_icons.py --check`, `openspec validate "unify-desktop-radius-and-nunito-weights" --strict`) and verify zero warnings or failures.
- [x] 4.2 Keep part VI in `todo.txt` marked `VI. done` and confirm no stray files remain in `assets/fonts/`.
