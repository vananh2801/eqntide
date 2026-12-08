# Tasks

## 1. Editor navigation layout

- [x] 1.1 Render the 13 visible categories as a single column of full-width selectable buttons with the first assigned icon and full labels. Use 12-pixel horizontal padding and icon-to-label spacing, 4-pixel vertical padding, and transparent idle unselected buttons. Preserve category selection behavior and verify row geometry, label alignment, icon scale, hover fills, and selected styling with layout tests.
- [x] 1.2 Move Batch DOCX, Settings, and About to the global status bar after the sidebar toggle and before the readiness dot. Verify the dividers after the first button and before the readiness dot, button order, 28-pixel rounded-square backgrounds, 4-pixel gaps, 20-pixel dividers, an 8-pixel layout gap before the readiness indicator, transparent idle fills, tooltips, accessible names, and active-tab styling.
- [x] 1.3 Keep navigation and Back actions, support direct switching between secondary views, and apply modal and busy blocking to status navigation. Verify unsaved work is preserved and navigation remains available during dirty LaTeX editing in standalone and Office sessions.
- [x] 1.4 Remove Recent category and insertion tracking, runtime and persisted history, and its icon assets. Verify legacy Recent settings load on Fractions, omit saved history, preserve other preferences, and palette insertion leaves the preferences file untouched.

- [x] 1.5 Add the provided sidebar expand/collapse icons and persist label visibility with an expanded default. Verify both directions, 68-pixel compact width, symmetric icon padding, category selection, editor focus, and preference restoration. In secondary views use the provided pencil icon and shared Back action, verifying focus restoration and preservation of the sidebar mode.

## 2. Window sizing and integration

- [x] 2.1 Fit the 210-pixel and 68-pixel sidebar modes and complete one-row footer at the verified `1058 x 570` logical-pixel default and minimum size. Update viewport and layout tests to check unclipped labels, a three-row palette, canvas and LaTeX spacing, and the 40-pixel status bar and both Save variants at the minimum across representative DPI settings.
- [x] 2.2 Verify the integrated change with `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.
