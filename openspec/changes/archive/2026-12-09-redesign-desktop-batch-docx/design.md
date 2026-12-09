# Design

## Context

See proposal.md for motivation and the delta specs for observable behavior. `app/batch_ui.rs` currently combines input additions, options, and run actions in one card, then draws progress, totals, view toggles, and a virtualized list separately. `batch/model.rs` stores `flat_selected` and `tree_selected`; `app/events.rs` builds row log strings and adds document failures to the same counter used for equation errors.

The desktop supports a minimum 1058 x 570 logical-pixel viewport, Ayu Light/Dark, optional image backgrounds, adaptive accent, and software/GPU rendering. `app/shell.rs` currently shows the editor footer whenever an Office session exists, including secondary views. Batch workers report completed item outcomes, not an explicit current-file start event.

## Goals / Non-Goals

**Goals:**
- Give the virtualized queue the remaining viewport height while keeping its controls and run actions stationary.
- Use one folder tree and one selection per document and use structured state for rendering outcomes and run feedback.
- Compose exactly one footer on the Batch view, including during Office sessions.
- Preserve sequential document processing, output metadata, cancellation cleanup, and background-thread event boundaries.

**Non-Goals:**
- Redesigning Editor, Settings, About, or global navigation.
- New conversion targets, output destinations, file removal workflows, persistent queues, or confirmation dialogs for clearing the in-memory queue.
- Per-equation progress, time estimates, or inferred current-file activity. No worker protocol extension is needed for this redesign.

## Decisions

### 1. Compose toolbar, queue workspace, summary, and a dedicated footer

Keep the existing Back action alone on its navigation row, following the shared secondary-view convention: no page title beside Back. A compact full-width toolbar contains `Add DOCX files…` and `Add folder…` on the left and the management group on the right. The queue workspace begins directly with virtualized folder-tree rows, without a presentation toolbar or selected-count captions. Keep the management group in the exact order `Select all`, `Deselect all`, `Clear all`.

```text
+------------------------------------------------------------------+
| [< Back]                                                         |
| [Add files...] [Add folder...] [Select all][Deselect all][Clear all]|
| +--------------------------------------------------------------+ |
| |                                                              | |
| |--------------------------------------------------------------| |
| | [v] [x] Documents/                            [Open folder]   | |
| |       [x] chapter-01.docx                Completed             | |
| |       [x] chapter-02.docx                Failed [Details]      | |
| |       [ ] appendix.docx                  Ready                 | |
| +--------------------------------------------------------------+ |
|------------------------------------------------------------------|
| Target [...]  Size [Auto v]  [ ] Overwrite      [Convert 12 files]  |
| Navigation / bridge | Equations: ...  Document failures: ...       |
+------------------------------------------------------------------+
```

Allocate the footer before the central workspace, using the existing shell panel fill and divider conventions. Route Batch to its own footer rather than calling the editor footer because `session.is_some()`. Preserve the existing composition for other views. Extract cohesive batch rendering/action modules rather than growing the already large `batch_ui.rs`.

Use the existing two target dropdown options (`To OMML`, `To Modern MathType`), Auto/Fixed sizing with the existing 4..=72 pt override, and persisted preferences. Shorten the overwrite caption to `Overwrite originals`; expose the replacement behavior in hover/help text. Keep normal target controls at 30px and queue actions at 24px. Reserve enough width for the longer target and fixed font value, measuring action labels rather than relying on the sketch's proportions.

Alternative: a settings side panel would reduce queue width and depart from the editor's footer pattern. A wizard would add unnecessary steps to repeated batch runs.

### 2. Store one selection per document

Replace the two selection booleans with one shared `selected` state. Remove the BatchView enum, the App presentation field, flat-list rendering, and mode-dependent output actions; there is only a folder tree. Update every row, group checkbox, selected counter, and scheduling caller to use this single state rather than keeping two booleans synchronized.

Folder selection derives checked/indeterminate/unchecked from all descendants, even when collapsed. Global selection acts on all entries. Standalone inputs appear under Individual files; additive imports retain prior selections, selecting only new entries. Duplicate-to-folder source-root upgrades preserve selection and output behavior.

Queue selections are transient, so no settings migration is required. The alternative of synchronizing two booleans leaves duplicated truth and unnecessary failure cases.

### 3. Separate run snapshot from current selection

Capture selected indices, target, overwrite mode, and scheduled total at run start. Freeze queue edits and option changes until completion, but allow folder expansion, details, and available output actions without resetting BatchRun totals.

Changing idle selections updates the queue count and `Convert N files` label without rewriting a completed run's denominator or erasing row outcomes. Clearing removes entries, result/details state, collapse state, run counters, and transient report references; it retains batch preferences and does not delete saved files. Starting a new run resets the summary and clears stale outcomes/output actions only for scheduled entries.

Alternative: reusing selection count as a completed-run denominator makes old progress misleading after selection changes.

### 4. Use structured row outcomes and bounded details

Introduce explicit row states for Ready, Waiting, Completed, Completed with errors, Failed, and Stopped, with structured counts and diagnostic text. Keep the existing output metadata separate. Do not infer state by parsing prefixes such as `Error:` or splitting a formatted log string.

Render bounded name and outcome areas, reserving space for applicable output and Details actions. Expose full paths on hover and in details; use a keyboard-accessible Details action for terminal outcomes. Open a bounded, scrollable detail dialog/popover following existing modal styling and focus handling; include source, result counts, output path when present, and the complete available error text. Closing it returns focus to the invoking row action.

A successful output with nonzero equation errors is Completed with errors and retains its output action. Preserve existing tree-specific placement of Open folder. Ready/Waiting remain honest statuses: the current protocol does not identify an active file, so do not label the next uncompleted row Processing.

Alternative: tooltip-only diagnostics are inaccessible from keyboard and unrestricted inline logs compete with filenames.

### 5. Retain tab-local status statistics and cancellation phases

Keep completed/scheduled counts internally; omit the progress bar and selected-count captions. Render equation counts and document failures in the status bar content area using a left-to-right label, derived from BatchRun whenever the Batch tab is active. This must be independent of self.status so other tabs cannot overwrite it. Remove the separate summary panel to return its height to the queue. Track document failures separately from the four equation counters. Display explicit equation units, avoiding a generic Errors value that mixes file failures and equation errors. Preserve report generation and final status-bar outcomes.

Represent Ready, Running, Stopping, Finished, and Stopped as explicit or consistently derived run phases. Stop sets the existing cancellation flag; the footer immediately shows disabled `Stopping…` until `BatchDone`. It then marks unfinished scheduled rows Stopped and restores idle controls. No fabricated percentage changes or forced worker termination are introduced.

Alternative: immediately returning to idle after Stop permits queue mutation before worker cleanup finishes.

### 6. Reuse desktop appearance and lightweight empty guidance

Use ThemeTokens and existing widget helpers, including image-background opacity and adaptive accents. Keep row dividers and tree connectors neutral; use the normal primary accent for Convert. Clear all remains a neutral secondary action. Preserve SVG artwork and shared scrollbar behavior.

When empty, retain the input toolbar, disabled management group, and footer; leave the workspace below them blank. No presentation switch is displayed in empty or populated states. Do not show placeholder guidance, a drop-zone frame, or a file-upload illustration. File/folder pickers are the supported input path; native file drag-and-drop must not queue documents.

## Risks / Trade-offs

- [Old tests encode independent selections and old labels] -> Update those assertions and add behavior coverage for folder selection, exact management order, and completed-run preservation.
- [Minimum-height and Office footer regressions] -> Assert layout bounds at 1058 x 570, with both targets, Auto/Fixed values, and standalone/Office contexts; inspect Light/Dark and image-background variants.
- [Old outputs coexist with a new selected subset] -> Clearly separate the current selection count from the last-run summary and reset only scheduled rows on rerun.
- [Cancellation races with final item completion] -> Keep results received before BatchDone; mark only unfinished scheduled entries stopped and retain existing cancellation/atomic-write tests.
- [Large lists and long errors] -> Retain row virtualization, bound text/action regions, and scroll only row content or the opened details surface.

## Migration Plan

Implement selection/state changes first, then footer/workspace composition and diagnostic feedback, followed by regression verification. No on-disk format or public API migration is needed; persisted target, font, overwrite, and appearance preferences remain compatible. Rollback restores the previous desktop model/layout without modifying generated documents or settings schema.
