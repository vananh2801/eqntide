# Tasks

## 1. Selection and storage

- [x] 1.1 Model ten optional math snapshots and test partial selection, pin-only duplicate detection, first-gap allocation, digit 0, capacity, move, swap and cancellation.
- [x] 1.2 Add per-user atomic storage and test restart, malformed entries, unsupported versions, stale writes and save failure in temporary directories.
- [x] 1.3 Connect snapshot insertion to the canvas and test editable nested fractions, replacement, independent copies and single-step undo.

## 2. Desktop controls

- [x] 2.1 Register pin.svg, pin-pinned.svg, trash.svg and grip-vertical.svg and verify outline/filled rendering in light and dark themes.
- [x] 2.2 Add the single wide pin button, context pin action and fixed Ctrl+D or Cmd+D binding. Test selection retention, empty selection and reserved shortcut conflicts.
- [x] 2.3 Render ten stable rows without an ordinary header. Verify previews, Trash/grip order, empty rows, overflow scrolling, dedicated replacement and confirmed removal.
- [x] 2.4 Implement handle dragging and Ctrl+M navigation. Test destination highlighting, formula-only drag previews, cancellation, menu retention and absence of accidental insertion.
- [x] 2.5 Document mouse and keyboard management in the change specifications and check the described actions against the controls.

## 3. Canvas commands

- [x] 3.1 Route exact standalone `\pin` to the shared picker. Test Up, Down, Enter, Delete, Backspace, Esc and focus restoration with and without a selection.
- [x] 3.2 Handle immediate digits 1 through 9 and 0. Test empty positions, reordered slots, combined input, duplicate events and continued typing.
- [x] 3.3 Cover `\pi`, ordinary Tab completion, buffered expressions, Text spans and source editing with regression tests. Document quick recall and verify both example digits.

## 4. Integration

- [x] 4.1 Exercise mouse-only and keyboard-only workflows from pinning through reordering, restart, recall and undo. Confirm identical slot mappings and unchanged source formulas.
- [x] 4.2 Run the repository precommit workflow and verify formatting, workspace Clippy, all-target tests and rustdoc pass without warnings.

## 5. Picker presentation refinement

- [x] 5.1 Match command popup styling, align row contents, grow previews adaptively and position standard-height footer controls after Zoom. Verify adaptive width, row alignment and right-edge placement tests.
- [x] 5.2 Verify the rendered picker image and rerun all four required workspace checks without warnings.

## 6. Preview clarity

- [x] 6.1 Preserve readable tall formulas, snap preview origins to device pixels and use 16 DIP action artwork with readable state-specific contrast. Verify tall-expression and device-pixel mapping tests at five DPI scales.
- [x] 6.2 Rerun all required workspace checks and validate the updated OpenSpec change.

## 7. Menu spacing and dismissal

- [x] 7.1 Keep ordinary navigation headerless, separate the number gutter from highlights and reserve formula/action/scrollbar spacing. Verify headerless geometry and long-formula padding tests.
- [x] 7.2 Dismiss on outside clicks while preserving canvas selection and saved slots. Verify command, replacement and movement cancellation tests.
- [x] 7.3 Run all four required workspace checks and validate the updated OpenSpec change.

## 8. Removal confirmation

- [x] 8.1 Replace removal undo with confirmation for ordinary Trash and Delete actions. Reuse session-close modal styling and focus controls. Verify pointer approval/cancellation, Escape, backdrop behavior, initial focus and persistence failure tests.
- [x] 8.2 Run all required workspace checks and validate the updated OpenSpec change.

## 9. Stable picker and pin-only button

- [x] 9.1 Put the slot number in the confirmation heading and remove the subtitle. Verify rendered heading text and existing modal behavior tests.
- [x] 9.2 Isolate row controls from parent layout and reserve a stable scrollbar gutter. Match command-list row spacing and verify repeated-frame column stability at four DPI scales.
- [x] 9.3 Use a single centered 68 DIP pin button after a section separator. Pin a selection, preserve existing pins and open the menu without a selection. Verify width, separator, icon centering, arrow absence and pin-only behavior.
- [x] 9.4 Run the required workspace checks and validate the updated change.

## 10. Compact row spacing

- [x] 10.1 Reduce the number gutter and formula padding, restore 16 DIP action artwork and tighten action spacing while retaining 24 DIP targets. Verify existing geometry, stability, pointer and pixel-alignment tests and all required workspace checks.

## 11. Balanced number gutter

- [x] 11.1 Increase and balance spacing around slot numbers and reduce trailing move-icon spacing. Verify existing geometry, device-pixel alignment and repeated-frame stability tests, then run all required workspace checks.

## 12. Single-line picker hints

- [x] 12.1 Remove the numeric recall hint and merge move/removal hints into the navigation line. Size the popup to fit that line within the viewport. Verify existing layout and stability tests and run all required workspace checks.

## 13. Caret suspension and LaTeX paste

- [x] 13.1 Hide the canvas caret and suspend blinking during pin navigation. Block both mouse buttons from moving the caret or opening its context menu on dismissal. Verify blink and rendered-canvas pointer tests.
- [x] 13.2 Route source-box paste by focus or unobscured hover and buffer inline command paste without duplicating its prefix or insertion. Verify source focus/hover and first-frame/focused-command paste tests.
- [x] 13.3 Run all required workspace checks and validate the updated change.

## 14. Source editor pin availability

- [x] 14.1 Keep source pin actions enabled and route them by active editor focus. Verify source focus/hover behavior and that retained canvas selections cannot be pinned from the source context.
- [x] 14.2 Run all required workspace checks and validate the updated change.

## 15. Source focus tracking

- [x] 15.1 Track actual LaTeX source focus independently of hover and preserve focus through picker navigation. Verify source/canvas focus routing and run all required workspace checks.

## 16. Fixed shortcut in the system table

- [x] 16.1 Fix Ctrl+D as a reserved system binding and remove pin shortcut customization/state. Verify reserved-key rejection and legacy preference migration tests.
- [x] 16.2 Remove the separate shortcut editor and show Pin selection in the read-only left column, increasing both table heights to fit eleven rows. Verify rendered layout and row visibility tests.
- [x] 16.3 Run all required workspace checks and validate the updated change.

## 17. Source editor pin integration

- [x] 17.1 Open the shared picker immediately on typed source \pin and support exact-trigger cancellation, slot digits, source focus and pointer insertion.
- [x] 17.2 Substitute saved LaTeX without validating its surrounding context, close the menu and preserve normal parse feedback, Ctrl+Z and Backspace.
- [x] 17.3 Validate selected source before pinning, report errors in the bottom status bar and share duplicate detection and full-capacity replacement without stale canvas fallback.
- [x] 17.4 Run all required workspace checks and validate the updated change.

## 18. Drag edge scrolling

- [x] 18.1 Auto-scroll while dragging near either list edge so hidden slots can be reached, preserve swap/gap behavior and stop after release or cancellation. Verify real pointer drags across the clipped list in both directions.
- [x] 18.2 Run all required workspace checks and validate the updated change.

## 19. Drag scrolling outside the list

- [x] 19.1 Extend drag scrolling above and below the list across the active app window, preserve edge scrolling and verify hidden targets, stationary pointers and window boundaries.
- [x] 19.2 Run all required workspace checks and validate the updated change.

## 20. Move handle trailing padding

- [x] 20.1 Inset the move handle 4 DIP from the row border, retain compact action spacing and verify picker geometry, pointer actions, required workspace checks and OpenSpec validation.

## 21. Formula-only drag preview

- [x] 21.1 Remove the Move/Swap drag label, preserve the formula preview and reordering behavior, and run required workspace checks and OpenSpec validation.

## 22. Invocation-specific picker placement

- [x] 22.1 Anchor keyboard-opened pickers to current canvas/source caret geometry, flip at window edges and preserve footer-pin positioning. Verify both invocation methods on both surfaces, wrapping, geometry updates and footer reopening.
- [x] 22.2 Run all required workspace checks and validate the updated change.

## 23. Pin and grip icon semantics

- [x] 23.1 Use the supplied outline/filled pin icons and six-dot grip, show the filled state for matching selections on either editor, tint Trash red on hover and preserve 16 DIP geometry. Update relevant rendering checks and run required workspace checks and OpenSpec validation.

## 24. Placeholder templates

- [x] 24.1 Render saved template placeholders in picker and drag previews using shared canvas decoration, preserve bounded sharp layout and keep render markers out of snapshots. Verify integral/radical/matrix geometry and persistence.
- [x] 24.2 Focus the first inserted placeholder across the complete pin without entering older slots, preserve navigation and single-step undo, and verify multi-part templates and literal squares.
- [x] 24.3 Run all required workspace checks and validate the updated change.

## 25. Remove unused SVGs

- [x] 25.1 Audit SVG references including palette manifests and Office export scripts, remove unused legacy/new icon files and verify asset checks, required workspace checks and OpenSpec validation.

## 26. Adaptive footer pin accent

- [x] 26.1 Apply the active image accent to the enabled outline pin, preserve selected/disabled colors and theme fallback, update the existing background integration check and run required workspace checks and OpenSpec validation.

## 27. Dedicated replacement mode

- [x] 27.1 Clarify the full-collection prompt, show only replacement hints and disable management keys and dimmed action icons without hover feedback. Verify pointer and keyboard suppression.
- [x] 27.2 Close the picker and restore editor focus after successful mouse/keyboard replacement, preserve selection and retain pending state on storage failure. Run regression and required workspace checks and validate OpenSpec.

## Workflow follow-up

- Sync the three reconciled capability deltas into the main specs and validate the result.
- Archive the completed change after sync and verify the archived artifacts and task count.
