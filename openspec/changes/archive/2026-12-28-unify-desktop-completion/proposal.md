# Proposal

## Why

`apps/desktop/src/app/keyboard/completion.rs` (955 lines) and `apps/desktop/src/app/canvas/source_completion.rs` (827 lines) implement the same LaTeX `\command` autocomplete experience independently. Maintaining two copies has already caused behavioral drift (`Ctrl+Space` key-release stripping differs, reserved `\pin` / `\pin0`..`\pin9` suppression differs, and popup rendering, focus-lock, `Ctrl+Arrow` placeholder jumping, and candidate caching are duplicated), making any autocomplete improvement require editing two large modules in lockstep.

## What Changes

- Extract a shared desktop LaTeX completion engine, key-interception helpers, and virtualized suggestion popup widget under `apps/desktop/src/app/` used by both the Equation canvas command popup and the `LaTeX source` box.
- Unify `Ctrl+Space` press/release consumption, `Tab`/`Shift+Tab` focus-lock suppression, cyclic `Up`/`Down` navigation, `Enter` acceptance, `Ctrl+Arrow` empty-placeholder navigation, candidate caching, and virtual-scrolled popup rendering.
- Align reserved `\pin` / `\pin0`..`\pin9` prefix handling across both surfaces and remove duplicated helper cruft (such as unused parameters and duplicated `char_to_byte` indexing).

## Capabilities

### New Capabilities
<!-- None; all behavior belongs to existing desktop LaTeX typing capability. -->

### Modified Capabilities
- `desktop-latex-typing`: Align `Ctrl+Space` key-release handling and reserved `\pin` / `\pin0`..`\pin9` prefix suppression across the Equation canvas command popup and `LaTeX source` box so both surfaces share identical completion ergonomics.

## Impact

- Affects `apps/desktop/src/app/keyboard/completion.rs`, `apps/desktop/src/app/canvas/source_completion.rs`, and their focused UI test suites (`canvas_input_tests/commands_cases.rs`, `source_completion_tests.rs`).
- Reduces ~1,780 lines of duplicated completion logic before Wave 2 refactors `App` state and prepares a clean single place for future autocomplete enhancements.
- Preserves all existing placement, 5-row cap, single-line truncation, and `Ctrl+Arrow` placeholder navigation guarantees.
