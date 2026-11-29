# Design

## Context

See `proposal.md` for motivation. Currently, [`App::draw_command_popup`](../../../desktop/src/app/keyboard.rs#L485-L515) renders suggestions inside an `egui::ScrollArea` (`id_salt("canvas-command-suggestions")`) and calls `resp.scroll_to_me(None)` unconditionally whenever `index == selected`. Because `draw_command_popup` runs every UI frame, egui continuously pulls the scroll offset back to the selected item whenever the user scrolls away with the mouse wheel or scrollbar thumb.

Additionally, `egui::ScrollArea` persists its scroll offset in `egui::Memory` across popup dismissals and reopens under the same persistent `id_salt`.

## Goals / Non-Goals

**Goals:**
- Ensure `resp.scroll_to_me(None)` runs as a one-shot action triggered only by:
  1. Opening a fresh command popup (`Input::opened()`),
  2. Changing the command buffer text (via `TextEdit::changed()`, `Tab` completion, canvas text insertion/deletion helpers, or bare-command auto-completion on `Enter`), or
  3. Changing the selected suggestion via `ArrowUp` / `ArrowDown`.
- Keep manual scroll offsets intact across idle frames, mouse-wheel scrolling, scrollbar dragging, and non-editing cursor moves (`ArrowLeft`, `ArrowRight`, `Home`, `End`, pointer clicks inside the textbox).

**Non-Goals:**
- Changing suggestion filtering, ranking, `Tab` completion semantics, or popup visual styling.
- Modifying scroll behavior of other `ScrollArea` instances outside the Equation Canvas command popup.

## Decisions

### Decision 1: Track a one-shot `needs_scroll: bool` flag on `commands::Input`
Add `pub needs_scroll: bool` to `commands::Input` (mirroring the existing `needs_focus` and `sync_cursor` one-shot flags on the same struct).

- **Why:** `commands::Input` already owns popup lifecycle state and is mutated by both `keyboard.rs` (`draw_command_popup`, `handle_command_key`, `commit_command`) and `commands::Input` mutation methods (`opened`, `insert_char`, `backspace`, `delete`, `set_name_end`). Keeping the flag on `Input` prevents missing any mutation path regardless of whether the canvas or the popup `TextEdit` holds focus.
- **Trigger sites:**
  - `Input::opened()` initializes `needs_scroll: true` so reopening the popup discards any stale `ScrollArea` offset persisted in `egui::Memory`.
  - `Input::insert_char`, `Input::backspace` (when a character is removed), `Input::delete` (when a character is removed), and `Input::set_name_end` set `needs_scroll = true`.
  - In `draw_command_popup`: `if text_resp.changed()` sets `input.selected = 0; input.needs_scroll = true;`.
  - In `draw_command_popup` and `handle_command_key`: `ArrowDown` / `ArrowUp` when `count > 0` set `input.needs_scroll = true`.
- **Consumption site:** In `draw_command_popup`, capture `let scroll_to_selected = input.needs_scroll;`, set `input.needs_scroll = false;` once candidates are rendered (even if `candidates.len() <= 8` or `candidates.is_empty()` so a pending flag never leaks into a later filter state), and call `if is_selected && scroll_to_selected { resp.scroll_to_me(None); }`.

**Alternative considered:** Diffing `(prev_name, prev_selected)` inside `egui::Memory` data across frames. Rejected because `Input` already models transient UI sync flags (`needs_focus`, `sync_cursor`), and tracking directly on `Input` handles reopen vs same-text edge cases cleanly without extra `egui::Memory` state.

## Risks / Trade-offs

- **Candidate list transitions from `<= 8` to `> 8` items or `0` items:** Clearing `input.needs_scroll` at the end of `draw_command_popup` (rather than only inside the `ScrollArea` branch) prevents a stale `needs_scroll = true` from surviving across unrelated frames.
- **Multi-frame smooth scroll in egui:** Calling `resp.scroll_to_me(None)` on a single frame requests egui's `ScrollArea` to scroll the target rect into view in its state update for that frame. Automated headless egui tests should verify both wheel/drag scroll retention over multiple frames and scroll-to-selection after `ArrowDown`/`ArrowUp`/text edit across two frames.
