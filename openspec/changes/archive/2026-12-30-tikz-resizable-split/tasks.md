# Tasks

## 1. Settings Schema & Localization

- [x] 1.1 Add `TIKZ_SPLIT_RATIO_RANGE` (`0.2..=0.8`), `DEFAULT_TIKZ_SPLIT_RATIO` (`0.5`), and `Settings::tikz_split_ratio` in `apps/desktop/src/settings/mod.rs`, register `tikz_split_ratio` in `SETTINGS_SCHEMA` (`apps/desktop/src/settings/schema.rs`) with `step_inv = 100.0`, and verify with unit tests in `apps/desktop/src/settings/tests.rs` covering defaults, clamping, invalid-type fallback, versioned migration, and same-version drift reconciliation (`cargo test -p eqntide-desktop settings`).
- [x] 1.2 Add localized `tikz.column_scale` and `tikz.column_scale_tooltip` strings to `locales/en/desktop.json`, `locales/vi/desktop.json`, and `locales/ru/desktop.json`, and verify catalog coverage with `cargo test -p eqntide-desktop i18n`.

## 2. Footer `Column scale` Control & Lightweight Two-Frame Drag Preview

- [x] 2.1 Add transient `SplitDragState` (`start_ratio`, `preview_ratio`, `covered_focus`) to `TikzState` (`apps/desktop/src/app/tikz/state.rs`) and add a `ui::layout::vertical_separator` + `Column scale` `level_drag_value` control (`20/80`..`80/20`, `5%` drag/wheel/arrow steps, click-to-edit matching `Image width`, parsing `35`/`35%`/`35/65`) immediately to the left of `Image width` in `apps/desktop/src/app/tikz/footer.rs`, registered in `ZoneKind::Footer`; verify drag-release persistence, zero disk writes while dragging, cancel on `Esc`/focus-loss/modal/`!primary_down()`, and discrete wheel/arrow/text commits via `cargo test -p eqntide-desktop tikz`.
- [x] 2.2 Update `draw_tikz_tab` and `PreviewWheelRegion` in `apps/desktop/src/app/tikz/view.rs` to split panes by `self.persisted.tikz_split_ratio` (default `0.5`, preserving `SPACE_MD` gap with no center divider handle), render two lightweight Batch-drop-styled dashed frames with centered pane labels and live percentages whenever `self.tikz.split_drag` is active (skipping text layout and preview painting while preserving `covered_focus` and dismissing open completion popups), and include `split_ratio_bits` in `PreviewWheelRegion`; verify zero `TikzLayout` layout passes during drag and accurate post-drag `Ctrl+Wheel` zoom anchoring via `cargo test -p eqntide-desktop tikz`.

## 3. Two-Tier Responsive Pane Headers & Stale Preview Notification Dot

- [x] 3.1 Implement deterministic single-pass two-tier compaction in `apps/desktop/src/app/tikz/header.rs`: Tier 1 hides `TikZ code` / `Preview` titles when tight, Tier 2 collapses `Add CWL`, `Template`, and `Preview` to icon-only buttons (`file-upload`, `template`, `eye`) with localized tooltips and accessible labels preserved while keeping the `76px` zoom control full-width, plus narrow horizontal padding compaction for inline `Template` header (`Reset` | `Cancel` `Save`) and wrapped centered empty-preview placeholder in `apps/desktop/src/app/tikz/view.rs`; verify across `en`, `vi`, and `ru` at `20/80`, `50/50`, and `80/20` on `MIN_WINDOW_SIZE` with `cargo test -p eqntide-desktop tikz`.
- [x] 3.2 Keep the right pane title permanently as `Preview` in `apps/desktop/src/app/tikz/header.rs`, paint a subtle circular accent notification dot with a `card_bg` cutout ring at the top-right corner of the `Preview` button whenever the preview is stale (in both full and icon-only states), and show `TextKey::TikzPreviewStale` in the button tooltip while stale; update existing stale-header tests in `apps/desktop/src/app/tikz/tests/export_cases.rs` and `apps/desktop/src/app/tikz/tests.rs` and verify with `cargo test -p eqntide-desktop tikz`.

## 4. Workspace Verification & Code Quality

- [x] 4.1 Run all EqnTide pre-commit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm zero warnings and all tests passing.
