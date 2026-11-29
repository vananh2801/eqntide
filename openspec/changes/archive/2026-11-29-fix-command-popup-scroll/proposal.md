## Why

When browsing long suggestion lists in the Equation Canvas inline `\` command popup (such as `\left` or an empty `\` prefix), scrolling with the mouse wheel or dragging the scrollbar currently snaps back to the highlighted item as soon as scrolling stops. Auto-scrolling to the highlighted item on every frame fights manual pointer scrolling instead of only keeping keyboard navigation and text edits in view.

## What Changes

- Restrict suggestion-list auto-scrolling in the Equation Canvas command popup so it only scrolls the highlighted entry into view when:
  - the command popup opens fresh,
  - the command textbox content changes (typing, deletion, paste, `Tab` completion, or failed bare-command expansion), or
  - `ArrowUp` / `ArrowDown` changes the highlighted suggestion.
- Preserve the user's manual scroll offset across mouse-wheel scrolling, scrollbar dragging, pointer movement, and non-editing cursor motion (`ArrowLeft`, `ArrowRight`, `Home`, `End`, clicking inside the textbox).

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-latex-typing`: Refine `Command suggestion navigation and Tab name completion without committing` so manual scrolling in the command popup suggestion list is preserved and auto-scroll to the focused suggestion occurs only on popup open, textbox content changes, or `ArrowUp`/`ArrowDown` selection changes.

## Impact

- `desktop/src/commands.rs` (`commands::Input` state for one-shot scroll-to-selection tracking).
- `desktop/src/app/keyboard.rs` (`draw_command_popup`, `handle_command_key`, `commit_command`).
- `desktop/src/app/tests/canvas_input_tests.rs` (UI scroll-preservation and keyboard-navigation tests).
