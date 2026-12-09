# Proposal

## Why

About currently puts application information, updates, report-folder controls, and support into one large card separated by repeated dividers. Splitting it into cohesive cards like Settings makes the page easier to scan and brings issue reporting next to the reports users need to attach.

## What Changes

- Replace the single About container with three full-width cards in order: application information, **Updates**, and **Support & error reports**.
- Keep the logo, version, description, author, license, and repository link together, with compact metadata that wraps when needed.
- Place the wrapping error-report folder path and **Open folder**, **Choose folder…**, and **Reset default** controls before the issue-report action.
- Match Settings card styling and spacing; remove separators between cards and repeated section headings.
- Preserve manual update checks, inline update states, folder persistence, and validated browser actions.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-ui-theme`: Define the three-card About hierarchy, compact metadata, shared Settings styling, and wrapping report-folder layout within the existing full-width secondary-tab requirement.

## Impact

- Primary implementation: `apps/desktop/src/app/about_ui.rs`, reusing the existing `full_width_card` widget and theme spacing.
- Verification: About geometry and scroll regressions under `apps/desktop/src/app/tests/layout_theme_tests/`, plus existing update, browser-link, and report-folder tests in `apps/desktop/src/app/tests/update_tests.rs`.
- No new dependencies, persisted-setting migrations, update protocol changes, or changes to Settings behavior.
