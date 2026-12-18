# Design

## Context

See proposal.md for motivation. Pinning uses the editor's selected fragment rather than the copy helper's whole-equation fallback. Canvas command entry, source TextEdit history, theme tokens and confirmation modals already provide the surrounding interaction patterns.

## Goals / Non-Goals

Keep digit positions stable across gaps, reorder operations and restarts. Share one collection across both editors, while keeping pin management outside equation undo history. Cloud sync and editing saved snapshots in place are outside this change.

## Decisions

### Keep ten independent structured snapshots

Store ten optional MathML snapshots in stable positions. Normalize default root wrappers and attribute order for cross-editor duplicate detection while retaining meaningful attributes, text and empty structure. Structured snapshots preserve information that a LaTeX-only round trip can lose.

Pin only the active editor selection. Parse a selected source fragment independently, including when its surrounding source is invalid. Report validation failures in the bottom status bar and never substitute an older canvas selection. Existing matching pins remain unchanged.

### Persist independently from ordinary preferences

Use versioned pinned-formulas.json beside desktop settings, with ten nullable MathML entries. Retain gaps, skip invalid entries independently and keep the earliest duplicate. Protect unreadable or unsupported files from automatic overwrite.

Compare the current file against the loaded baseline before committing. Stage writes in a same-directory tempfile, flush, sync and atomically persist before publishing the in-memory change. Report stale-writer or storage errors and retain prior slots. Pin data survives ordinary settings resets.

### Separate navigation, movement, replacement and removal

Ordinary navigation supports arrows, Enter, slot digits, Ctrl+M movement and Delete removal. Dragging swaps two optional entries, which also handles moving into an empty position. Esc cancels movement before closing navigation; outside clicks dismiss without moving the canvas caret.

At capacity, retain the new snapshot as pending and show “All 10 slots are full. Select a formula to replace.”. Display only selection/Enter replace/Esc hints. Disable Ctrl+M, Delete, Trash and grip interaction, including hover backgrounds and drag cursors. Successful persistence closes the picker and restores the originating editor selection/focus. A failed save keeps the pending snapshot and picker.

Only ordinary Trash/Delete actions request removal. Reuse the session-close modal frame, dim backdrop and focus controls. The title identifies the slot, there is no subtitle, Remove initially owns focus and Cancel/Esc preserve the pin. Backdrop clicks leave the modal open. Publish removal only after persistence succeeds, then resume the picker. Provide no removal undo button.

### Keep invocation placement independent of the footer

Use one centered 68×30 DIP footer pin button after a vertical separator following Zoom, without a dropdown arrow. Footer clicks open above its right edge.

Keyboard invocation records whether it came from canvas or source. Resolve the current caret after that editor's layout, including canvas zoom or source wrapping/scrolling, and capture its opening rectangle. Prefer a 6 DIP gap below the caret, flip above when needed and clamp horizontally to the window. Hold the opening rectangle stable as focus and scroll animations settle. Rendering the footer cannot overwrite keyboard placement.

### Match command suggestions with stable geometry

Ordinary navigation has no title/count header and one footer hint line; replacement uses its explicit prompt and shorter hint. Measure the active messages as well as formula width. Grow within viewport bounds before shrinking long previews.

Use the shared themed scrollbar with a 220 DIP maximum list viewport. Preserve command-suggestion row gaps and compact empty rows. Render at 22 px per em before DPI scaling, allowing complex previews up to 128 DIP in height. Snap texture origins and paint at exact device dimensions.

Reserve a 28 DIP number gutter outside highlights, 4 DIP formula padding, a 6 DIP formula/action gap, two 24 DIP action targets separated by 2 DIP, and 4 DIP trailing padding. Use 16 DIP artwork and a fixed scrollbar gutter with a 2 DIP rounding allowance. Allocate each row once and isolate controls in fixed child layouts to prevent hover/DPI feedback from shifting action columns.

### Reuse canvas placeholder rendering

Decorate only cloned rendering trees with the canvas's placeholder layout markers. Cache the ink texture with empty-slot rectangles and draw the same transparent dashed outlines in the list and drag preview. Measure decorated templates and bound raster size before painting, retaining literal square glyphs as ordinary content.

Saved and editable math never receive rendering markers. On canvas insertion, compare canonical node IDs before and after insertion and focus the first newly inserted empty stop across the complete fragment. Existing editor navigation and insertion history provide Tab/Shift+Tab and one-step undo/redo.

### Scroll through hidden drag destinations

Use 28 DIP edge bands and continue scrolling above/below the list across the active app window's full width. Increase speed with proximity to the edge up to 320 DIP per second and request repaint while the pointer stays still. Bound frame time and stop at content limits, release, cancellation, the vertical middle or the window boundary.

Keep a grabbing cursor, translucent formula preview and destination outline, without Move/Swap text. Resolve a drop only against the visible portion of a row, so hints and clipped rows cannot receive it.

### Keep command interpretation local to desktop

Intercept exact standalone \pin in the canvas Math-mode command buffer. Immediate digits 1–9 and 0 select stable slots, including combined input, without duplicate insertion from key/text events. Backspace returns to \pi editing. Other commands retain buffered Enter behavior, and canvas Text spans retain literal input. Local user slots do not belong in the shared LaTeX parser.

For source typing, capture the exact new trigger range using byte offsets derived from TextEdit character cursors. Open immediately, suspend source editing and pause parsing of the temporary trigger. Substitute saved LaTeX without context validation or added braces, even inside another command, then let normal parsing report errors. Cancel removes only the captured trigger. Source button/shortcut navigation uses an empty insertion range. Apply clean pre-trigger text and post-insertion cursor states to TextEdit's undoer.

### Preserve focus and clipboard behavior

Hide the canvas caret and stop blink scheduling during navigation or removal confirmation. Block primary/secondary pointer edits and canvas Cut/Paste behind the picker. Outside dismissal cannot reposition the canvas caret or open its context menu.

Route paste to the source box by actual focus or unobscured hover before canvas dispatch, dismissing navigation as necessary. Hover alone does not change which editor pin actions use. Inline command paste stays buffered until Enter and reuses a redundant leading backslash at the start.

### Use fixed shortcuts and semantic artwork

Reserve Ctrl+D, or Cmd+D on macOS, for pin selection. Remove customization and ignore obsolete pin_shortcut settings and conflicting palette overrides. Show the action read-only beneath Esc in the eleven-row system column, with both tables sharing the derived 392 DIP height.

Use pin.svg and pin-pinned.svg according to matching selections on either editor. The enabled outline pin follows an active image accent; filled and disabled pins use selected/disabled semantic colors. Accent matching and Solid/Image mode switches update tint immediately.

Use trash.svg followed by grip-vertical.svg. Ordinary row actions use 80% foreground intensity at rest, the grip brightens on hover/drag and Trash turns red on hover. Replacement controls remain dimmed and inert.

## Risks / Trade-offs

- Accidental insertion during dragging → separate preview, Trash and grip targets and accept drops only on visible rows.
- Focus transfer or source-scroll motion → capture the resolved opening caret and restore precise source cursor state.
- Shortcut collisions → reserve the system chord and keep Ctrl+M local to ordinary picker navigation.
- Sensitive saved math → retain local storage and exclude formula content from diagnostic logging.
- Concurrent writers → compare the file baseline and reject stale mutations.

## Migration Plan

Missing pin storage starts empty. Register pin.svg, pin-pinned.svg, grip-vertical.svg and trash.svg. Remove unused star-pinned.svg, star-unpinned.svg, menu-order.svg and pin-off.svg after checking desktop and Office asset references. Older builds ignore the separate pin file on rollback.
