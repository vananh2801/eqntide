# Design

## Context

See `proposal.md` for motivation. Across the desktop application, placeholder navigation and `Tab` handling currently live in three places:

1. **Equation canvas** ([keyboard/mod.rs](../../../apps/desktop/src/app/keyboard/mod.rs) and [canvas/painting.rs](../../../apps/desktop/src/app/canvas/painting.rs)): locks `tab: true` on `equation-canvas` and handles `Key::Tab` / `Shift+Tab` inside the `!modifiers.command && self.ime.is_empty()` branch to dispatch `Move::NextPlaceholder` / `Move::PreviousPlaceholder`.
2. **Canvas inline `\command` popup** ([keyboard/completion.rs](../../../apps/desktop/src/app/keyboard/completion.rs)): locks `tab: true` (plus `.lock_focus(true)`) on `canvas-command-input`, consumes `Tab`/`Shift+Tab` to call `jump_command_placeholder`, and dismisses `command_input` on almost any `modifiers.command` key press in `handle_command_key`.
3. **`LaTeX source` box** ([canvas/source_completion.rs](../../../apps/desktop/src/app/canvas/source_completion.rs)): locks `tab: true` on `latex-source`, consumes `Tab` to accept suggestions when `source_completion.open` is true, and consumes `Tab`/`Shift+Tab` to jump empty `[]`/`{}` slots when the suggestion list is closed.

Additionally, `SYSTEM_SHORTCUTS` in [shortcuts.rs](../../../apps/desktop/src/shortcuts.rs) renders read-only shortcut badges (`Tab` / `Shift+Tab`), and `locales/{en,vi,ru}/desktop.json` contains completion hints and status messages mentioning `Tab/Enter`.

## Goals / Non-Goals

**Goals:**
- Rebind placeholder navigation uniformly to `Ctrl+ArrowRight` (next) and `Ctrl+ArrowLeft` (previous) across Equation canvas, canvas inline `\command` popup, and `LaTeX source` box.
- Make `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` dedicated to placeholder navigation in `LaTeX source` and `\command` (no-op when no empty placeholders exist, never falling back to word-jump).
- Remove `Tab` suggestion acceptance from `LaTeX source` autocomplete so both autocomplete surfaces accept only via `Enter` or pointer click.
- Keep all existing focus locks (`tab: true` on `equation-canvas`, `latex-source`, and `canvas-command-input`) and all existing non-locked `Tab` / `Shift+Tab` focus traversal (modals, Settings, Batch, etc.) untouched.
- Keep `Ctrl+ArrowLeft` / `Ctrl+ArrowRight` reserved against custom palette bindings (already enforced in `shortcuts.rs` and `preferences/shortcuts/capture.rs`) and update Settings badges and localized hints.

**Non-Goals:**
- Introducing any new focus-cycling system or unlocking `Tab` focus escape out of `equation-canvas`, `latex-source`, or `canvas-command-input`.
- Changing `Ctrl+Shift+ArrowLeft` / `Ctrl+Shift+ArrowRight` word selection in `TextEdit` or `Ctrl+Arrow*` word navigation in ordinary inputs (such as Settings shortcut search).
- Changing `ArrowUp`/`ArrowDown`/`Enter`/`Esc`/`Ctrl+Space` autocomplete controls or modal focus behavior.

## Decisions

### 1. Shared modifier predicate for `Ctrl+ArrowRight` / `Ctrl+ArrowLeft`
Match placeholder navigation when:
- Key is `egui::Key::ArrowRight` (next) or `egui::Key::ArrowLeft` (previous),
- Control modifier is active using the same cross-platform rule as `suppress_text_edit_readline_chords`: `modifiers.ctrl || (!cfg!(target_os = "macos") && modifiers.command)`,
- `!modifiers.alt && !modifiers.shift` (and `!modifiers.mac_cmd` on macOS).

*Rationale*: On Windows and Linux this matches both real `Ctrl` events and synthetic UI tests that construct either `Modifiers::CTRL` or `Modifiers::COMMAND`. Excluding `Shift` preserves `Ctrl+Shift+Arrow*` word selection in `egui::TextEdit`. Excluding `mac_cmd` on macOS keeps native `Cmd+ArrowLeft`/`Cmd+ArrowRight` line-start/line-end intact.

*Alternative considered*: Matching `modifiers.command` on all platforms. Rejected because `Cmd+ArrowLeft`/`Cmd+ArrowRight` is line-home/line-end on macOS.

### 2. Dedicated placeholder consumption in `LaTeX source` and `\command` popup (no word-jump fallback)
In both `draw_command_popup` ([keyboard/completion.rs](../../../apps/desktop/src/app/keyboard/completion.rs)) and `prepare_source_completion_before_edit` ([canvas/source_completion.rs](../../../apps/desktop/src/app/canvas/source_completion.rs)), consume matching `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` key events before `egui::TextEdit` runs—regardless of whether an empty `[]`/`{}` slot currently exists—and in `handle_command_key`, handle `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` before the generic `if modifiers.command` dismissal guard.

*Rationale*: Keeps behavior identical to the Equation canvas and the previous `Tab` behavior: pressing the placeholder shortcut when no empty slot exists never unexpectedly jumps the cursor to an unrelated word boundary or closes the `\command` popup.

*Alternative considered*: Falling back to `egui::TextEdit` word-jump when no empty placeholder exists. Rejected by user preference for strict, predictable placeholder-only behavior on these two surfaces.

### 3. Keep existing `tab: true` focus locks and swallow `Tab` / `Shift+Tab` as a no-op on locked editor surfaces
- **Equation canvas**: Keep `EventFilter { tab: true, ... }` in `canvas/painting.rs`, remove the `Key::Tab` match arm in `keyboard/mod.rs`.
- **Canvas `\command` popup**: Keep `.lock_focus(true)` and `EventFilter { tab: true, ... }` in `keyboard/completion.rs`. Keep consuming `Tab`/`Shift+Tab` and stripping `\t` text events in `draw_command_popup` (and returning `true` for `Key::Tab` in `handle_command_key`) without jumping placeholders or accepting suggestions.
- **`LaTeX source` box**: Keep `EventFilter { tab: true, ... }` in `canvas/source_completion.rs`. Always consume `Tab`/`Shift+Tab` and strip `\t` text events before `TextEdit` (whether `source_completion.open` is true or false) without accepting suggestions, jumping placeholders, or leaving focus. Remove `Tab` from `accept_pressed` so only `Enter` (and pointer click) accepts suggestions.

*Rationale*: Preserves existing focus lock boundaries so accidental `Tab` presses inside math editing surfaces never kick focus out of the editor, insert literal `\t`, or prematurely dismiss the `\command` popup, while leaving all non-locked `Tab`/`Shift+Tab` focus traversal untouched.

### 4. Unify `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` handling when `source_completion.open` is true
In `prepare_source_completion_before_edit`, run `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` placeholder jumping unconditionally while `latex-source` has focus (and pin navigation is closed), just like `canvas-command-input`. When a jump moves the caret off the active `\token`, `update_and_draw_source_completion` already dismisses the suggestion list on the same frame.

*Rationale*: Matches the existing `\command` popup behavior (`\frac{\al|}{}` + placeholder jump -> jumps to second `{}` and closes suggestions).

### 5. Settings shortcut display and localized hints
Update `SYSTEM_SHORTCUTS` in `shortcuts.rs` to display `"Ctrl+→"` for `Next placeholder` and `"Ctrl+←"` for `Previous placeholder`, and update `locales/{en,vi,ru}/desktop.json`:
- `shortcuts.chord.next_placeholder` -> `"Ctrl+→"`
- `shortcuts.chord.previous_placeholder` -> `"Ctrl+←"`
- `completion.source_select_hint` -> remove `Tab/` so it matches `completion.select_hint` (`"↑↓ select · Enter complete · Esc hide"` and localized equivalents)
- `session.complete_command` -> remove `Tab/` (`"Complete the LaTeX command with Enter or cancel with Esc before saving."` and localized equivalents)

## Risks / Trade-offs

- **TextEdit event consumption on `Ctrl+ArrowLeft` / `Ctrl+ArrowRight`**: `egui::InputState::consume_key(Modifiers::CTRL, Key::ArrowRight)` ignores extra `Shift` in `egui` unless `Shift` is explicitly excluded. → **Mitigation**: Use a helper that checks exact modifier flags (`(modifiers.ctrl || (!cfg!(target_os = "macos") && modifiers.command)) && !modifiers.alt && !modifiers.shift && !modifiers.mac_cmd`) via `input.events.retain(...)` (just like `consume_ctrl_space`) so `Ctrl+Shift+Arrow*` is never accidentally consumed.
- **Stale tests asserting old `Tab` behavior**: Existing tests across `commands_cases.rs`, `source_completion_tests.rs`, `session_tests.rs`, `matrix_tests.rs`, and `shortcut_tests.rs` send `Key::Tab` to test placeholder movement or source suggestion acceptance. → **Mitigation**: Update all affected tests to assert `Ctrl+ArrowRight`/`Ctrl+ArrowLeft` placeholder navigation, `Tab`/`Shift+Tab` locked no-op behavior, and `Enter`/click-only acceptance in `LaTeX source`.
