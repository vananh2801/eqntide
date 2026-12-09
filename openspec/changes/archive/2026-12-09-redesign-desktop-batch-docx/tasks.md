# Tasks

## 1. Folder-tree selection state

- [x] 1.1 Remove BatchView, the App presentation field, flat rendering, and the Folders/Files controls; use one selected value per entry. Verify hierarchy and tri-state collapsed-descendant selection tests pass.
- [x] 1.2 Preserve selections and results during additive imports and standalone-to-folder upgrades. Verify folder-tree regression tests cover new entries, deduplication, and retained run totals.

## 2. Structured outcomes and run lifecycle

- [x] 2.1 Replace string-parsed row status with structured outcomes and detail payloads, retaining output metadata and existing error-report generation. Verify event/model tests distinguish clean completion, partial equation errors, whole-document failure, waiting, and stopped outcomes.
- [x] 2.2 Separate document-failure counts from equation totals and preserve the captured run total independently of current idle selection. Verify mixed-result tests and rerun tests show correct file progress, correct equation units, and unchanged outcomes for unscheduled rows.
- [x] 2.3 Implement Running/Stopping/terminal feedback around the existing cancellation flag and BatchDone event. Verify Stop immediately enters Stopping, cannot be requested repeatedly, keeps editing locked until completion, preserves late completed outcomes, and marks only unfinished scheduled rows Stopped; keep existing cancellation/atomic-output regression tests passing.

## 3. Toolbar, queue, and footer composition

- [x] 3.1 Extract cohesive batch workspace/footer/action rendering from the existing large UI module and compose a fixed batch footer in the shell. Verify layout tests show Back alone without an adjacent page title, exactly one batch footer in standalone and Office sessions, and returning to Editor restores its controls, session, equation, and LaTeX draft.
- [x] 3.2 Move input additions into the top toolbar and place Select all, Deselect all, Clear all together in that exact order right-aligned in the input card, with Clear all immediately right of Deselect all. Update label/action tests to verify no Clear list remains, deselection retains rows/results, and clearing resets queue and displayed summary without deleting files or changing preferences.
- [x] 3.3 Render the folder tree directly below the input card without a presentation toolbar or selected-count captions. Verify empty/populated layout and collapse/expand scrollbar reclamation.
- [x] 3.4 Render the persisted two-target selector, independent Auto/Fixed batch size, overwrite option, and right-aligned Convert N files / Stop / Stopping action in the footer. Verify zero-selection and running disabled states, preference persistence, and 1058 x 570 bounds with both targets and Fixed sizing.
- [x] 3.5 Remove the progress panel and render equation statistics and document failures left-aligned in the status bar. Verify statistics return unchanged after switching tabs and unrelated transient status updates, and Clear all resets them.

## 4. Row details, appearance, and user guidance

- [x] 4.1 Keep bounded row diagnostics and keyboard-accessible details. Verify folder/subfolder and standalone output actions, with no redundant actions on folder-derived file rows.
- [x] 4.2 Apply existing theme/widget helpers throughout the reorganized view, including neutral Clear all, SVG icons, shared scrollbars, background opacity, and adaptive accent. Verify theme/layout coverage for Light/Dark and Solid/Image backgrounds with empty, populated, running, stopping, and completed states; inspect representative rendered views at minimum and larger sizes.
- [x] 4.3 Document the single folder-tree queue and Individual files group; verify no user instructions advertise a flat-list mode.

## 5. Integration verification

- [x] 5.1 Read and apply `.agents/skills/eqntide-precommit/SKILL.md` to implementation changes, then pass `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` with zero warnings.
- [x] 5.2 Run `openspec validate redesign-desktop-batch-docx --strict` and verify every changed requirement has implementation/verification coverage and the diff remains scoped to this redesign.
