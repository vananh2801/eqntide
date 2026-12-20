# Tasks

## 1. Complete command suggestions

- [x] 1.1 Audit canonical symbols, parser-only symbols, explicit recipes, native parser commands and aliases against completion; record the supported standalone inventory and justified context-only exclusions in `design.md`, verifying the known spacing aliases and parser-only symbol omissions are covered.
- [x] 1.2 Remove the eight-result cap and support catalog-backed control-symbol prefixes consistently across rendering, Tab, Enter and arrows; verify command tests cover `lef` containing every `left` result, exact-match/case priority, `\,`, `\:`, `\;`, `\!`, named spacing aliases and insertable parser-only symbols.
- [x] 1.3 Preserve bounded popup scrolling and raw-expression entry; verify headless popup tests reach matches beyond the first eight, preserve manual scroll, reveal keyboard selection, and retain argument errors, Tab completion, `\frac{1}{2}`, custom fences and immediate `\pin` behavior.

## 2. Pace held-arrow navigation

- [x] 2.1 Add a private shared hold controller with one menu owner and repaint deadline; verify deterministic time-driven tests for immediate press, no repeat before 350 ms, first repeat at 350 ms, 100 ms later repeats, native-repeat suppression and no catch-up bursts after stalled frames.
- [x] 2.2 Route canvas-command, focused-command-textbox and canvas/source pinned picker navigation through the controller once per frame; verify input tests cover both directions, wraparound, duplicate-event routing, selected-row visibility, replacement and keyboard-move modes.
- [x] 2.3 Reset ownership on release, direction change, buffer edits, focus loss, mode transitions and dismissal; verify input regressions for reopen while held, both arrows held and fresh presses after cancellation, with digit recall and modal confirmation behavior intact.

## 3. Extend Empty-row highlights

- [x] 3.1 Extend only empty slots' hover/click/selection rectangles through unused action space; verify UI geometry tests exclude number gutters and scrollbars while preserving occupied action positions, preview padding, popup width and replacement-mode disabled icons.
- [x] 3.2 Check empty and occupied rows with mouse hover and keyboard selection at 100%, 125%, 150%, 175% and 200% scale in light/dark themes; record the visual outcome in this change's `design.md` and verify no right-side action gap remains on Empty rows.

## 4. Drag selected canvas fragments to the pin button

- [x] 4.1 Add pending/active fragment-drag state and arbitrate presses within actual selected visual regions before caret changes; verify input tests preserve click-below-threshold, Shift selection, ordinary drags from outside, nested selections and selected-fragment/caret preservation during an active drag.
- [x] 4.2 Render placeholder-aware drag preview and Batch DOCX-style dashed/ready feedback within the unchanged footer button; verify UI tests transition from guidance at drag start to ready over the button and back, without layout movement or prematurely opening the picker.
- [x] 4.3 Complete valid releases once through the shared snapshot save path using current-frame enabled target geometry; verify partial-fragment saving, first-gap allocation, duplicates, full-collection replacement/cancel, persistence failure, unchanged equation/selection and no equation undo entry.
- [x] 4.4 Clear pending gestures on outside release, Esc, focus loss, window exit, tab changes, blocking modals and invalidated equation revisions; verify no stale-coordinate acceptance, duplicate click/save, later-frame replay, pin-reorder interference or Batch DOCX file-drag interference.
- [x] 4.5 Review drag feedback with light/dark themes, adaptive image accent and fractional DPI, including incomplete templates; record the visual outcome in `design.md` and verify crisp previews, preserved placeholders and a stable 68 DIP button.

## 5. Integration checks

- [x] 5.1 Run the combined editor flows for broad command filtering, held navigation, drag-to-pin, full-slot replacement and source-origin pin navigation; verify no lost editor focus, stuck repeat, selection mutation or unintended insertion, and record results in `design.md`.
- [x] 5.2 Read and follow `.agents/skills/eqntide-precommit/SKILL.md`, then run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked` and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`; verify all required checks pass with zero warnings before finishing code edits.
- [x] 5.3 Run `openspec validate refine-command-and-pin-interactions --strict`; verify the final change artifacts pass and every completed implementation task has recorded evidence.
