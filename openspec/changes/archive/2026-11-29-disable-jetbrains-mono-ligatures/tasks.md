# Tasks

## 1. Switch Monospace Font Asset

- [x] 1.1 Update `register_fonts` in `desktop/src/app/gpu.rs` to embed `../../../assets/fonts/JetBrainsMono-2.304/JetBrainsMonoNL-Regular.ttf` for `"jetbrains-mono"` and add a unit/layout regression test verifying `|=` shapes as two distinct non-ligated glyphs (`2` glyphs rather than `1` ligature glyph) in `egui::FontFamily::Monospace`, then verify `cargo test -p eqntide-desktop --locked` passes.
- [x] 1.2 Remove the unreferenced `assets/fonts/JetBrainsMono-2.304/JetBrainsMono-Regular.ttf` binary, update `NOTICE` to reference `JetBrainsMonoNL-Regular.ttf`, and update `test_staged_fonts_exclude_pdfs_and_keep_licenses` in `tests/python/test_native_integration.py` to assert `JetBrainsMonoNL-Regular.ttf` (and absence of `JetBrainsMono-Regular.ttf`), then verify `python3 -m unittest tests/python/test_native_integration.py` passes.

## 2. Final Verification

- [x] 2.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, and verify all checks exit with zero warnings.
