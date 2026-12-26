# Proposal

## Why

The desktop application currently binds `Tab` and `Shift+Tab` to placeholder navigation across the Equation canvas, inline `\command` popup, and `LaTeX source` box—and also accepts `LaTeX source` autocomplete suggestions on `Tab`. Rebinding placeholder navigation to `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` and removing `Tab` suggestion acceptance aligns all editor surfaces around `Enter`/click for autocomplete and reserves `Tab` / `Shift+Tab` strictly for existing focus navigation without altering current focus-lock boundaries.

## What Changes

- **Equation canvas placeholder navigation**: Replace `Tab` / `Shift+Tab` placeholder movement with `Ctrl+ArrowRight` (next placeholder) and `Ctrl+ArrowLeft` (previous placeholder). Keep the existing `tab: true` focus lock on the Equation canvas so `Tab` / `Shift+Tab` stays a no-op there without losing canvas focus.
- **Canvas inline `\command` popup placeholder navigation**: Replace `Tab` / `Shift+Tab` empty-slot (`[]` / `{}`) cycling with `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` (dedicated to placeholder navigation: when no empty placeholder exists, the caret stays put rather than moving by word, and pressing `Ctrl+ArrowLeft` / `Ctrl+ArrowRight` does not dismiss the popup). Keep the existing focus lock on `canvas-command-input` so `Tab` / `Shift+Tab` stays a no-op without inserting `\t`, accepting suggestions, or moving focus out.
- **`LaTeX source` box placeholder navigation and autocomplete**:
  - Replace `Tab` / `Shift+Tab` empty-slot (`[]` / `{}`) cycling with `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` (dedicated to placeholder navigation with wraparound; when no empty placeholder exists, the caret stays put rather than falling back to word-jump; if suggestions are open and jumping moves off the active `\token`, the suggestion list closes).
  - Remove `Tab` acceptance from `LaTeX source` command autocomplete so only `Enter` and pointer click accept suggestions (matching the canvas `\command` popup).
  - Keep the existing `tab: true` focus lock on `latex-source` so `Tab` / `Shift+Tab` does not insert `\t`, accept suggestions, jump placeholders, or escape focus; all existing non-locked focus traversal (modals, Settings, Batch, etc.) remains unchanged.
- **Settings shortcuts table and localization**:
  - Update the read-only system shortcuts entries (`Next placeholder` and `Previous placeholder`) in Settings from `Tab` / `Shift+Tab` to `Ctrl+→` / `Ctrl+←`.
  - Update localized hints (`completion.source_select_hint`, `session.complete_command`, `shortcuts.chord.next_placeholder`, and `shortcuts.chord.previous_placeholder`) across `locales/{en,vi,ru}/desktop.json` to remove `Tab` from completion instructions and reflect `Ctrl+→` / `Ctrl+←`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-latex-typing`: Rebind placeholder navigation in the canvas `\command` popup and `LaTeX source` box from `Tab` / `Shift+Tab` to `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` (no-op when no empty placeholders exist), remove `Tab` suggestion acceptance in `LaTeX source` autocomplete, and keep `Tab` / `Shift+Tab` locked as a no-op inside these editor surfaces.
- `desktop-custom-shortcuts`: Update the read-only system shortcuts rows for `Next placeholder` (`Ctrl+→`) and `Previous placeholder` (`Ctrl+←`) and update the text-editing scenario so plain `Ctrl+ArrowLeft` / `Ctrl+ArrowRight` is dedicated to placeholder navigation inside `LaTeX source` and `\command` while `Ctrl+Shift+Arrow*` and other standard text-editing chords remain functional.
- `desktop-pinned-formulas`: Update post-insertion placeholder navigation in the canvas from `Tab` / `Shift+Tab` to `Ctrl+ArrowRight` / `Ctrl+ArrowLeft`.

## Impact

- Desktop keyboard and editor modules: `apps/desktop/src/app/keyboard/mod.rs`, `apps/desktop/src/app/keyboard/completion.rs`, `apps/desktop/src/app/canvas/source_completion.rs`.
- Shortcuts metadata and localization: `apps/desktop/src/shortcuts.rs`, `locales/en/desktop.json`, `locales/vi/desktop.json`, `locales/ru/desktop.json`.
- Desktop UI and integration tests: `apps/desktop/src/app/tests/canvas_input_tests/commands_cases.rs`, `apps/desktop/src/app/tests/source_completion_tests.rs`, `apps/desktop/src/app/tests/session_tests.rs`, `apps/desktop/src/app/tests/matrix_tests.rs`, `apps/desktop/src/app/tests/shortcut_tests.rs`, `apps/desktop/src/app/pins/tests.rs`.
