# Design

## Context

See `proposal.md` for motivation and the two delta specs for observable behavior. This design is needed because command filtering, two keyboard routes, canvas pointer selection and footer pin actions interact across modules.

Current implementation findings:

- `commands::suggestions` truncates ordinary results to eight but returns every `left` match; the popup already has a scrollable path when candidates exceed eight.
- `Input::is_command_prefix` admits alphabetic buffers and matching `left...` templates. Catalog entries for comma, colon, semicolon and exclamation spacing therefore exist but cannot appear after typing their exact name.
- The catalog macro includes palette symbols and explicit commands in `COMMANDS`, but excludes `parser_symbols`. Native parsing also supports named spacing aliases missing from completion.
- Command navigation runs both through canvas key dispatch and through the focused popup textbox. Pins have canvas and source/footer dispatch paths. These paths currently advance selection directly from key events.
- Pinned rows always reserve action width in their preview rectangle, even when the slot is empty.
- Canvas painting places the caret at the drag origin before extending selection, which prevents reusing the selected fragment as a drag payload. The footer pin already funnels snapshots through duplicate/full-slot/persistence handling.

## Goals / Non-Goals

**Goals:** Keep timing and pointer ownership explicit, reuse existing snapshot storage and validation, and make every listed completion reachable without increasing the visible menu height.

**Non-Goals:** New parser syntax, new settings for repeat timing, operating-system text dragging, dragging source-editor text, dropping formulas into other canvas positions, changing pinned-row reorder behavior, or implementing sections II-VI of `todo.txt`. The selection drag captured here starts on Equation Canvas; existing source click/shortcut pinning remains available.

## Decisions

### 1. Separate result completeness from viewport size

Remove the eight-result truncation from filtering. Keep case-sensitive matching, deduplication, exact-match priority and the current `left` fence ordering. Retain the bounded scroll area for long lists and ensure its placement and height fit the available window. Candidate count must not set unbounded popup height.

Use the same prefix classification for rendering, Tab, Enter and arrow navigation. Recognize catalog-backed standalone control symbols alongside alphabetic prefixes and partial fence recipes. Do not generalize this into matching arbitrary complete expressions: once an argument-bearing expression stops being a completion prefix, Enter must parse the raw buffer. Exact `pin` and digit recall keep their existing interception.

Alternative: increase eight to a larger fixed cap. Rejected because matches would still disappear for broad prefixes and another special case would remain for fences.

### 2. Audit the existing supported inventory without expanding the parser

Reconcile completion against palette symbols, `parser_symbols`, explicit command recipes, native parser commands and supported aliases. Start with the known omissions: `thinspace`, `medspace`, `thickspace`, `negthinspace` and standalone parser-only symbols such as `digamma`, `clubsuit` and `Vert`. Add insertable standalone symbols/aliases to the canonical completion inventory; retain or supply placeholder recipes and required-argument validation for argument-bearing commands. Contextual grammar such as unmatched `right`, `middle`, `end`, limits modifiers and raw row separators is not a standalone recipe.

Keep short labels for invisible spacing so users can distinguish it. Preserve the existing bare-command Space behavior; this change does not introduce a whitespace-only completion trigger. Test candidate coverage against a curated supported inventory and justify intentional contextual exclusions beside the audit, rather than accepting every parser token as an insertable formula.

Alternative: expose every parser token mechanically. Rejected because context tokens and incomplete argument syntax would become misleading insertions.

### 3. Share one navigation hold state across menu owners

Introduce a small private desktop navigation helper with the owning menu/mode, held direction and next repeat deadline. Process genuine press and release transitions; consume native repeat events without using them to advance. Advance once immediately for a fresh press, schedule the first repeat at press time + 350 ms, then schedule each accepted repeat at current time + 100 ms. A stalled frame produces at most one step. Request repaint at the next deadline only while a live hold owns an enabled menu.

All canvas-command, focused-command-textbox, canvas-pin and source/footer-pin routes must feed one owner once per frame rather than each applying a step. Preserve existing wraparound, selected-row visibility and other keys. Reset on release, direction change, window focus loss, buffer edits, popup closure or a transition between command, pin navigation, replacement and keyboard-move modes. When both arrows are held, the most recent fresh press owns navigation; releasing it stops repetition until a fresh press. A hold inherited from another mode never counts as a fresh press. Removal confirmation uses its existing modal navigation.

Alternative: throttle native repeat events. Rejected because the first-repeat delay and steady rate would still depend on host settings. Timer-owned navigation also gives deterministic input tests without wall-clock sleeps.

### 4. Expand only empty-row interaction geometry

Keep allocating one stable row and preserve occupied-row preview/action rectangles. For an empty slot, extend the preview's hover/click/selection rectangle to the row's right boundary, clipped to the list content viewport. Keep the number gutter outside and do not extend into the scrollbar. Emptiness is determined by slot content, not preview-cache availability; disabled icons on occupied replacement rows still reserve their normal area.

Alternative: remove the action columns from the overall popup layout for empty rows. Rejected because popup and action alignment must remain stable.

### 5. Arbitrate selection dragging before caret updates

Use separate pending and active canvas-fragment drag state, distinct from pinned-row reordering and native file drag state. On primary press inside the rendered selection, retain the original selection/caret and press position. Test actual selected visual regions rather than unrelated blank space inside a large bounding box. A release below the normal drag threshold performs the usual click/caret behavior. Crossing the threshold captures a normalized selected-math snapshot and starts the fragment drag without running the existing caret-reset/selection-extension branch. Presses outside the selection and selection-modifier gestures retain ordinary selection behavior.

While active, retain the selection, show a lightweight formula preview with the existing placeholder-aware preview renderer, and route release centrally even if the pointer is outside the canvas. The footer's current enabled button rectangle is the only accepting target. A valid release submits the captured snapshot once through the shared save path, never through an action that rereads a changed focused-editor selection. A full collection opens the existing footer-anchored replacement mode using that snapshot. Saving and cancellation do not edit the equation or create equation undo entries.

```text
Idle --> Press inside selection --> Pending
Pending --> Release below threshold --> Normal click --> Idle
Pending --> Cross drag threshold --> Dragging snapshot
Dragging snapshot --> Release over enabled pin --> Save or replace --> Idle
Dragging snapshot --> Cancel or invalid release --> Idle
```

Alternative: begin dragging any current selection on any canvas drag. Rejected because ordinary selection creation would become unreliable.

### 6. Borrow Batch DOCX appearance, retain a distinct drag lifecycle

Keep the 68 DIP footer button and its normal pin artwork. At fragment-drag start, tint its background with the active accent and draw a dashed outline; inside the button, use the stronger fill and solid outline from the Batch DOCX visual pattern. Match theme, adaptive accent and device-pixel alignment. Do not resize the button to fit instructions; its tooltip and formula preview provide context.

Clear pending/active drag state and feedback on release, Esc, focus loss, window exit, leaving the editor, modal blocking or equation revision invalidation. Reject missing current release coordinates. Track gesture completion so a release cannot also trigger the ordinary button click or later replay a save. Restore canvas focus on completion/cancellation unless the existing replacement picker takes ownership.

Alternative: reuse native file-drag state directly. Rejected because a canvas snapshot has different ownership and acceptance rules and must not affect Batch DOCX imports.

## Risks / Trade-offs

- Multiple keyboard routes can double-step or leave a stuck hold. Mitigation: one menu owner, press/release handling and tests spanning textbox/canvas/source routes and focus transitions.
- Deferring a press inside selection can change click or Shift-selection behavior. Mitigation: preserve the press context, commit ordinary click behavior below threshold, and explicitly test modifier selection and drags from outside.
- Broad completion lists can cost more layout work. Mitigation: retain bounded scrolling, avoid reparsing during filtering, and measure broad-prefix rendering before introducing caching or virtualization.
- Drop handling can run before footer geometry is refreshed. Mitigation: resolve completion centrally against current-frame enabled geometry; do not accept a stale rectangle from a prior layout.
- Invisible spacing and empty placeholders can make drag/completion success unclear. Mitigation: descriptive command labels, existing placeholder-aware previews and normal saved-pin feedback.

## Migration Plan

No persisted format or dependency migration is required. Implement and verify the tasks in this change, then ship through the normal release process. Rollback consists of reverting the interaction changes; pinned snapshots remain compatible. Planning artifacts do not mark implementation tasks complete.

## Implementation audit: command inventory

The completion audit covers all catalog palette symbols and recipes, all 14 `parser_symbols`, the native parser dispatch, its accent/large-operator tables, and `symbol_or_alias`. Existing catalog argument recipes and parser aliases remain authoritative. Missing standalone entries are:

- Parser-only symbols: `langle`, `rangle`, `llbracket`, `rrbracket`, `Vert`, `smallcirc`, `carriagereturn`, `Box`, `clubsuit`, `heartsuit`, `diamondsuit`, `spadesuit`, `digamma`, `Digamma`.
- Symbol aliases: `backslash`, `vert`, `lvert`, `rvert`, `lVert`, `rVert`.
- Spacing aliases: `thinspace`, `medspace`, `thickspace`, `negthinspace`. Punctuation spacing is already catalogued and needs prefix recognition.
- Native accents: `acute`, `grave`, `overgroup`, `overparen`, `underbreve`, `undercheck`, `underddddot`, `underdddot`, `undergroup`, `underhat`, `underring`, plus parameterized `overaccent` and `underaccent` recipes.
- Large operators: `bigsqcup`, `biguplus`, `ointclockwise`.

Contextual exclusions: `begin`/`end` require complete environments (offered through matrix/system recipes), `left`/`right`/`middle` require balanced fences (offered through fence recipes), `limits`/`nolimits` require a preceding operator, and `atop`/row separators require surrounding structure. A literal escaped space keeps the existing textbox Space contract and has visible named spacing alternatives. Text unescape helpers are text-body syntax, not independent math commands. No parser syntax is added by this audit.

## Verification evidence

- Command filtering: 10 command unit tests and 21 popup/canvas command tests passed, including complete broad-prefix reachability, control-symbol Tab/Enter, raw expressions and manual-scroll preservation.
- Arrow timing: deterministic controller tests cover the 350/100 ms deadlines, native repeat suppression, delayed frames, release, direction changes, owner changes and focus loss. Routed popup and pinned input tests cover duplicate routing, both editor origins and all three pin modes. Existing tap-only popup helpers now emit releases explicitly.
- Empty rows: software-rendered idle/hover/selected states passed geometry checks in Light and Dark at 100%, 125%, 150%, 175% and 200% DPI. Representative Light hover and Dark 175% selection captures were visually reviewed: the background fills unused action space, excludes the number gutter and scrollbar, and occupied actions stay aligned.

- Canvas drag input: eight focused regressions passed for partial/nested snapshots, click/Shift/ordinary selection arbitration, one-shot gap/duplicate/full-collection saves, storage rejection, replacement cancellation, focus/tab/modal/window/revision cancellation, preserved caret/selection and unchanged equation undo history.
- Drag feedback: the software renderer exercised 20 Light/Dark, Solid/adaptive-image and 100/125/150/175/200% DPI combinations. Guidance/ready/leave/re-enter/drop frames assert the fixed 68 DIP button, state-specific accent fill, no premature picker opening and one raster pixel per preview device pixel. Light ready and Dark adaptive 175% guidance captures were visually reviewed, including empty fraction/radical placeholders.

- Combined integration: `combined_command_hold_drag_replacement_and_source_recall_keep_focus_and_content` passed through broad-prefix navigation at timed hold boundaries, raw fraction commit, selection dragging into a full collection, replacement, canvas focus restoration, and source-origin recall with preserved content/focus. A separate regression checks arrow release after a modifier change to prevent a stuck hold.

### Final repository checks

The final code passed `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked` (946 passed, zero failed, eight existing ignored), and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, with zero warnings. The change also passed `openspec validate refine-command-and-pin-interactions --strict`. Validation ran on the Linux host with headless input and software-rendered visual checks; no release/package changes were made.
