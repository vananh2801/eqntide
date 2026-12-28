# Design

## Context

See `proposal.md` for motivation. Both `apps/desktop/src/app/keyboard/completion.rs` (955 lines) and `apps/desktop/src/app/canvas/source_completion.rs` (827 lines) drive an `egui::TextEdit` with a caret-anchored, direction-locked, virtual-scrolled 5-row suggestion popup backed by `crate::commands`. Although recent changes unified user-facing placement and `Ctrl+Arrow` placeholder navigation, the implementation remains duplicated across both files and has diverged on `Ctrl+Space` release stripping and reserved `\pin0`..`\pin9` suppression.

## Goals / Non-Goals

**Goals:**
- Extract one shared completion core module under `apps/desktop/src/app/` (for example `app/completion/` or `app/completion.rs`) owning the reusable state, key interception, candidate cache, placeholder navigation, and virtual-scrolled suggestion list UI.
- Keep surface-specific adapters thin:
  - Canvas command popup adapter owns the floating command input box, `Enter`-to-commit vs accept-suggestion transition, `\pin` picker trigger, and returning focus to the Equation canvas.
  - `LaTeX source` adapter owns multiline caret-row anchor geometry, source undo-friendly text replacement, and multiline `Up`/`Down` passthrough when the popup is closed.
- Eliminate the duplicated cyclic `Up`/`Down` wraparound, focus-lock frame-1 workaround, `Ctrl+Space`/`Tab`/`Enter`/`Ctrl+Arrow` interception, suggestion row rendering, and `char_to_byte` helper.

**Non-Goals:**
- Redesigning popup visual styling, row cap (`5`), fixed width (`400.0` DIP), or placement direction locking.
- Restructuring unrelated fields on `struct App` (handled in Wave 2 `refactor-desktop-app-state-and-shell`).

## Decisions

### 1. Shared completion module structure
Create a focused `apps/desktop/src/app/completion/` module (keeping every file well under 400 lines per `CODING_CONVENTIONS.md`):
- `completion/mod.rs`: shared `CompletionPopupState` (open flag, selected index, scroll sync trigger, cached candidates `(text, cursor_char, Arc<Vec<Command>>)`, anchor lock state), `is_reserved_pin_prefix`, and candidate resolution/refresh helpers.
- `completion/keys.rs`: pre-`TextEdit` input interception helpers for `Ctrl+Space` (press + release + space-text stripping), `Tab`/`Shift+Tab` focus-lock suppression + `"\t"` stripping, `Enter`/`Shift+Enter` capture, cyclic `ArrowUp`/`ArrowDown` selection movement, `Ctrl+Arrow` empty-placeholder jumping (`TextEdit::load_state` / `CCursorRange::one` / `state.store`), and `set_focus_lock_filter` + `move_focus(FocusDirection::None)`.
- `completion/popup.rs`: shared virtualized suggestion list widget (`show_styled_scroll_rows`, `LATEX_POPUP_MAX_VISIBLE_ROWS` threshold, single-line `…` row renderer, `scroll_to_virtual_row`, flat fallback loop, and bottom hint line) returning a typed `PopupOutcome` (`None`, `Accepted(usize)`, `Dismissed`).

*Alternative considered:* Putting the shared widget in `apps/desktop/src/ui/`. Rejected because `CODING_CONVENTIONS.md` reserves `ui/` for generic domain-agnostic widgets reusable by `dialog/`, whereas LaTeX command rows, `Command` metadata, and hint keys are specific to the editor surfaces in `app/`.

### 2. Unifying candidate caching and reserved `\pin` handling
- Store cached candidates directly inside the shared `CompletionPopupState` struct on both surfaces instead of splitting `egui::Context::data` temp storage (canvas) vs struct fields (source). This makes cache lifetime explicit, deterministic in tests, and trivial to invalidate on reset.
- Use one shared `is_reserved_pin_prefix(name)` predicate matching `"pin"` and `"pin0"`..`"pin9"` on both surfaces, replacing the 6 repeated inline `token.is_leading && input.name == "pin"` checks in `completion.rs`.

### 3. Clean adapter boundaries and cruft removal
- Remove the unused `_choose_suggestion: bool` parameter from `commit_command` and reuse `commands::char_to_byte_index` instead of duplicating `char_to_byte`.
- Keep all existing `#[cfg(test)]` popup-rect capture hooks working so `canvas_input_tests/commands_cases.rs` and `source_completion_tests.rs` continue verifying exact geometry without test churn.

## Risks / Trade-offs

- [Subtle focus-order differences between single-line canvas popup and multiline source `TextEdit`] -> Keep `focus_lock` and `Enter` commit-vs-accept decisions parameterized via a small `CompletionKeyConfig` struct passed by each adapter rather than branching on an opaque enum inside key helpers.
- [Regression in direction-locked placement or manual-scroll persistence] -> Run the full existing `canvas_input_tests/commands_cases.rs` (3,895 lines) and `source_completion_tests.rs` (1,810 lines) suites plus new parity tests for `Ctrl+Space` release and `\pin0`..`\pin9`.
