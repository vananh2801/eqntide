# Tasks

## 1. Shared controls

- [x] 1.1 Run `cargo test -p eqntide-desktop --all-targets --locked` before moving code and record failures, ignored captures and environment limitations for comparison.
- [x] 1.2 Move action buttons and selection controls into buttons.rs and controls.rs with their callers. Run standalone save, icon and disabled-control tests to verify response handling and opacity.
- [x] 1.3 Move cards, separators and overflow painting into cards.rs, layout.rs and scroll.rs. Check layout, palette overflow and styled scrolling tests against the baseline.
- [x] 1.4 Retire widgets.rs and document ownership in ui/mod.rs and docs/CODING_CONVENTIONS.md. Verify no stale widget imports remain and desktop tests compile including dialog/ui.rs.

## 2. Preferences and shortcuts

- [x] 2.1 Move tooltip handling into ui/tooltip.rs and migrate both views. Run tooltips_cases and confirm disabled controls show descriptions while headings stay tooltip-free.
- [x] 2.2 Share selectable options across binary cards, appearance and language. Add or extend tests for wrapping, selecting the current value and passive hover without dirty writes or sustained repaints.
- [x] 2.3 Split preferences views from apply, language synchronization and flush logic. Run preferences, i18n and background cases to check persistence, cache invalidation and title updates.
- [x] 2.4 Separate shortcut capture, filtering and rendering under preferences/shortcuts. Verify reserved keys, filtering, reset, override persistence and conflict resolution with shortcut tests.
- [x] 2.5 Document preferences ownership in module docs and verify no view imports helpers from the old settings_ui or shortcuts_ui modules.

## 3. Feature directories

- [x] 3.1 Group batch views, state, actions and drop handling under app/batch. Qualify crate::batch references and run batch, tree, drop and localized footer tests.
- [x] 3.2 Group palette view, ribbon and wheel under app/palette. Resolve crate::palette imports and run palette, wheel and keyboard navigation tests.
- [x] 3.3 Split About presentation into metadata, updates and diagnostics while retaining update actions in their existing owners. Run about_cases and update_tests including download controls.
- [x] 3.4 Update the feature directory map in docs/CODING_CONVENTIONS.md and compare it with the actual module tree. Verify desktop test imports compile without widening public APIs.

## 4. Shell

- [x] 4.1 Separate sidebar, status bar, footer and window configuration from shell orchestration. Preserve constants and IDs and run shell, navigation and status tests.
- [x] 4.2 Extract reusable status button and separator rendering where applicable. Verify hover, keyboard focus and disabled reasons in both themes.
- [x] 4.3 Document shell ownership and add or retain regression coverage for active-tab footer controls. Check minimum-width layout in English, Vietnamese and Russian across all tabs.

## 5. Dialogs and popups

- [x] 5.1 Separate modal frame, actions and focus helpers and document the lifecycle in ui/modal/mod.rs. Verify stable control IDs and focus order using existing modal tests.
- [x] 5.2 Split matrix, shortcut conflict and finish dialogs into app/dialogs and migrate shared lifecycle calls. Exercise dropdown Escape, arrow navigation, conflict action availability, opening Escape, busy state and Stop batch focus.
- [x] 5.3 Migrate batch details and pin confirmation to the shared helpers. Add or extend tests for return focus, bounded scrolling, backdrop clicks and explicit pin deletion.
- [x] 5.4 Compare completion, pin, mode and save popups. Extract only repeated presentation code and document any shared helper. Run popup tests for anchoring, IME avoidance, dismissal and keyboard selection.
- [x] 5.5 Verify standalone dialog tests for localized sizing, copy feedback and dismissal still pass independently of editor modal state.

## 6. Integration

- [x] 6.1 Audit the final dependency direction and visibility. Verify shared UI imports no App or feature business types and the diff preserves public interfaces, dependencies and persisted formats.
- [x] 6.2 Compare desktop interaction and layout results with phase 1, including available captures. Investigate differences in geometry, focus, shortcuts, scroll behavior or idle rendering.
- [x] 6.3 Follow the repository precommit skill and require zero warnings from `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked` and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.
