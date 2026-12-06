# Tasks

Work through the groups in order. M0 prepares the harness; M1-M3 complete story, baseline and rollback work before M4-M5 address sessions and source validation; M6 covers simplification and integration acceptance. Case IDs and expected outcomes are defined in the matrix in `design.md`. Each fix must include its own regression tests rather than deferring initial behavior coverage to the final group.

Check each task only after its full implementation and acceptance criteria pass. Native acceptance is deferred to one consolidated user test run after implementation and automated checks. Tasks combining completed code/package work with pending native criteria remain unchecked; coverage and procedures are recorded in `docs/OFFICE_ADDIN_NATIVE_TESTS.md`.

## 1. M0 - Harness and failure evidence

- [x] 1.1 Create WPS host fixtures with separate body, header, footer, footnote and text-frame storage and independent story instances; verify that ranges with equal offsets use different buffers and that ST01/ST02 reproduce the original failures.
- [x] 1.2 Add phase-specific failure injection for Delete, InsertXML, AddPicture, AddTextbox, metadata, source removal and restoration, including no-op and partial-throw behavior; verify that snapshot assertions distinguish unchanged, partially changed and committed states.
- [x] 1.3 Add mocked XHR and a fake clock controlling callback order, abort, normal timeout and transport timeout; verify that the harness reproduces SE01/SE02/SE03 without waiting five minutes of wall-clock time.
- [x] 1.4 Organize new tests into focused suites such as `test_story_safety.js`, `test_mutation_recovery.js` and `test_session_lifecycle.js` where needed; update `tests/wps/package.json` and the entry loader; verify that `npm test --prefix tests/wps` collects the new suites and the syntax checker runs.
- [x] 1.5 Document suite commands, case IDs and the distinction between mock, package and native coverage in `docs/TESTING.md`; verify that every ST/BL/RB/SE/SV case group maps to tests or a native procedure without using xfail to conceal core defects.

## 2. M1 - Story and target ownership in Word/WPS Writer

- [x] 2.1 Add target/story contexts and helpers that construct ranges from the source story in `wps-docs/scripts/story.js`; update `index.html` and registration; verify ST01-ST04 and shipped entry-order tests.
- [x] 2.2 Carry source ranges, document identity and the specific story instance through extraction, field and OMML discovery; verify that ST02/ST03 do not deduplicate or combine different stories with equal offsets and that ST05 retains the complete EMBED span/U+200C.
- [x] 2.3 Replace body-only `doc.Range` calls in text matching, trimming, suffix reads, paragraph access and continuation-font capture with verified story helpers; verify ST01-ST05 in both LaTeX-to-equation and equation-to-LaTeX directions.
- [x] 2.4 Preserve anchored source ranges for Writer Insert/Edit and single Toggle, targeting the original story rather than the active selection when Save returns; verify ST01/ST03/ST04 and existing fresh-wrapper/font-continuation tests.
- [x] 2.5 Move both Writer batch directions and grouped OMML rewriting to story-local bounds, length and cursor handling; verify ST05, SV05 and bounded lookups in `test_wps_collection_performance.js`.
- [x] 2.6 Audit and fix Word helpers that infer non-main-story targets from the active document or selection; derive subranges from the target Duplicate; verify ST01-ST05 with native fixtures and passing packaged-source/Ribbon tests after rebuilding Word.
- [x] 2.7 Record story support and fallback behavior in `docs/TESTING.md` and actual caveats in `docs/KNOWN_ISSUES.md` where needed; verify that unresolved stories stop before Delete and do not report successful conversion.

## 3. M2 - Limit baseline correction

- [x] 3.1 Add negative regressions BL01/BL02 for ordinary text positioned at +3pt/-3pt, subscript/superscript and paragraph formatting; verify that selection/document events alone do not change fixture text, fonts or dirty state.
- [x] 3.2 Remove global baseline normalization from Writer selection/document handlers while retaining Ribbon behavior and necessary action invalidation; verify BL01/BL02 and `test_wps_ribbon.js` together.
- [x] 3.3 Restrict post-import cleanup of following characters and paragraph marks using snapshots and imported-span ownership; verify that BL04 and ST05 preserve existing formatting and boundaries.
- [x] 3.4 Restore continuation formatting only after successful single/Edit/Insert/batch commits and clear ownership on failure/cancellation/supersession; verify BL03/BL06 and that highlighted selections or other documents receive no formatting changes.
- [x] 3.5 Preserve carrier-run font persistence and existing stored baselines; verify BL05, existing `test_caret_formatting.js` coverage and native save/reopen behavior at 12pt/24pt/72pt without changing depth coefficients.
- [x] 3.6 Update baseline/continuation guidance in `docs/TESTING.md`; verify that it distinguishes normal continuation from intentional positioning of existing text and includes BL01-BL06 in the native checklist.

## 4. M3a - Transactions and rollback in Word/WPS Writer

- [x] 4.1 Add per-item transaction state, rich-source snapshots, owner guards and committed/restored/recovery-required results in Writer `mutation.js`; verify RB01/RB03/RB06 and entry-order tests.
- [x] 4.2 Put single/Edit/selection replacements in `insertMathTypeAtDocRange` under the transaction contract, retaining platform-specific direct/collapsed-import workarounds; verify RB02 preserves the original `A $x$ B` after failed import, including rich formatting and OLE sources.
- [x] 4.3 Recover OMML/native-equation-to-LaTeX and grouped paragraph replacements in the original story; verify RB02/RB03/ST04, mixed OMML/MathType and paragraph/table boundary fixtures.
- [x] 4.4 Verify actual mutation, no-op and partial-throw outcomes, prevent duplicate source restoration, and separate optional shape-handle lookup/refresh errors from commit; verify RB03/RB08, BL06 and stale-inline-index regressions.
- [x] 4.5 Update Writer batch counts, diagnostics and stop policy so recoverable failures continue while source conflicts or recovery-required states stop; verify accurate Found/Converted/Skipped-Errors counts in RB06/RB07 and cleanup of the progress pane on every exit.
- [x] 4.6 Add snapshots and recovery to Word `ReplaceWordOMathWithLatex`, `InsertFlatOpcInline` and single/batch callers; verify RB01-RB03/RB07 through native failure injection without global Undo consuming user edits or committed items.
- [x] 4.7 Rebuild `EqnTide.dotm`, update packaged-source assertions to the final contract and add the native procedure for RB09; verify the Python Word package suite passes, VBA compiles in Word and Undo/Redo scope is recorded accurately.
- [x] 4.8 Document recovery states in `docs/TESTING.md` and host restoration limits in `docs/KNOWN_ISSUES.md` where needed; verify recovery errors identify the target, stop before the next item and do not retain snapshots or temporary state indefinitely.

## 5. M3b - Transactions and rollback in PowerPoint/WPS Slides

- [x] 5.1 Add Slides `mutation.js`, update load order and make `spanReplacer` record actual deletion; verify RB03/RB05, especially that Delete throwing before any deletion does not duplicate raw text during restoration.
- [x] 5.2 Stage replacement pictures/textboxes, verify required content and metadata, then remove the source in both Slides Edit/Toggle directions; verify RB04/RB05 and absence of staged shapes after failed replacement.
- [x] 5.3 Remove silent source deletion from commit, separate best-effort Select/refresh and manage temporary artifacts by transaction; verify RB06/RB08 and correct source/new-shape counts at every failure phase.
- [x] 5.4 Make PPT picture insertion return a shape handle and stage replacements before source removal in `ApplySessionReadyResult`, `ReplacePictureShapeWithLatexTextbox`, batch and bare-text conversion; verify RB04/RB05 using native injection with no source deletion before successful preparation.
- [x] 5.5 Preflight special shapes and support recovery of affected properties; decline targets that cannot be preserved before mutation; verify CO02/RB06 for transforms, z-order, hyperlinks, animations and groups without expanding group traversal.
- [x] 5.6 Rebuild `EqnTide.ppam`, update package assertions and add native procedures for RB07/RB09; verify the Python PPT suite passes, macros compile and partial batch failure does not remove other equations.
- [x] 5.7 Document presentation transactions, special-shape limits and EMF-to-PNG fallback; verify automated/native coverage mapping for RB01-RB09 and preservation of clipboard contents and original slide identity.

## 6. M4 - Session/action lifecycle, timeouts and re-entry

- [x] 6.1 Create WPS action generations and contexts at click time, before health/analyze/open requests; verify SE01 keeps B current when A/B open responses arrive out of order and cancels A when its stale ID arrives.
- [x] 6.2 Guard every callback with the current context and enforce request ownership and single settlement for wait/abort/timeout; verify SE02 prevents stale callbacks from clearing a newer wait and duplicate ready results commit once.
- [x] 6.3 Add owner invalidation and context cleanup for cancellation, supersession, close and switch events; preserve valid fresh wrappers and distinguish reopening the same filename; verify SE07, BL06, anchored Insert targets and no automatic revival when returning to an old document.
- [x] 6.4 Prevent Insert/Edit/Toggle from interleaving with an active WPS batch mutation, while allowing a new editor session to supersede an old session before mutation; verify SE08 and SE01 and that busy handling preserves active progress/context.
- [x] 6.5 Add busy guards for Word/PPT Insert/Edit/Toggle and one cleanup path; verify native SE08 re-entry through DoEvents cannot overwrite HTTP/target state and every exit releases the guard.
- [x] 6.6 Add constants for a 300s wait, 315000ms XHR timeout, three transport retries and 250/1000/2000ms backoff; continue polling after normal timeout; verify fake-clock SE03/SE04/SE05 and at most one wait in flight.
- [x] 6.7 After normal timeout, use the existing session snapshot to distinguish expired/404/cancelled sessions from waiting sessions and resume `/wait` when valid; verify SE06 avoids indefinitely polling missing sessions and applies ready results after timeout once.
- [x] 6.8 Treat malformed JSON, 401/403, unknown statuses and transport-retry exhaustion as terminal errors, clear the owning local state and cancel best-effort; verify SE05 preserves source content and continuation formatting.
- [x] 6.9 Document lifecycle diagrams, retry constants and the native Save-after-five-minutes smoke test in `docs/TESTING.md`; verify SE01-SE08 have mock results and native cells are honestly recorded as pass/fail/untested.

## 7. M5 - Source validation before mutation

- [x] 7.1 Carry source snapshots from click/discovery through the final callback in all four hosts; verify SV01/SV02 and that Insert uses the anchored target rather than the new active selection on Save.
- [x] 7.2 Check raw text and container identity before Slides span removal for Edit and Toggle without text-only relocation; verify SV01 preserves the same-length replacement `abc tail` and SV02 does not modify another identical formula.
- [x] 7.3 Check document/story/slide/shape ownership and actual source content before preparation and commit; verify SV03/SV04 safely stop for deleted targets or changed owners and do not redirect insertion when switching slides in one deck.
- [x] 7.4 Reuse Writer content signatures and add corresponding Word/PPT equation-target validation; verify SV05 tolerates rId/part-ID rewriting without false conflicts while rejecting actual source changes.
- [x] 7.5 Use strict ID mapping for batch responses, rejecting missing, duplicate or unexpected IDs instead of falling back to indexes; verify SV06 with reordered responses and at most one count/application per target.
- [x] 7.6 Align source-conflict stopping, counts and diagnostics with transaction results and release unused results/snapshots; verify SV01-SV06 preserve sources and committed items after partial success.
- [x] 7.7 Document source-conflict behavior and Unicode/CRLF/repeated-formula fixtures in `docs/TESTING.md`; verify CO04, existing reverse-offset/mixed-type suites and the native source-edit-during-session checklist.

## 8. M6a - Simplification after M1-M5 pass

- [x] 8.1 Check callers across the repository, then remove unused Slides `convertSnippet()` and the constant `getTargetMode()` callback; verify syntax/Ribbon tests, MathType requests from Insert/Edit/Toggle and continued bulk-endpoint use by batches.
- [x] 8.2 Consolidate nested Slides health checks into one step owned by the action generation; verify cold start, authentication, startup cancellation and SE01 without duplicate open requests.
- [x] 8.3 Remove redundant PPT `QueryBridgeTargetMode` plumbing and replace `WaitForBridgeTargetMode` with readiness retries that preserve actual startup behavior; verify native bridge-offline-to-launch-to-open flow and continued OMML restriction when the shared preference is OMML.
- [x] 8.4 Remove the dead `editKind <> "mathzone"` branch and outdated comments after checking every assignment; verify clean native OMML rejection and mixed selections that still convert supported items.
- [x] 8.5 Remove global edit offsets/state replaced by action contexts and unused Word OMath arrays/parameters; verify all callers, complete-field/U+200C, rollback and continuation regressions before removal.
- [x] 8.6 Update source/package assertions and documentation to the final structure; verify unchanged `main.js`/Ribbon entry names, script registration and VBA topology without adding runtime dependencies or frameworks.

## 9. M6b - Integration acceptance and handoff

- [x] 9.1 Run the complete WPS regression suite and communication/collection performance assertions after simplification; verify CO01/CO03/CO04 preserve 422 isolation, UI yields, bounded requests/lookups and visibility refresh.
- [x] 9.2 Rebuild both packages with `python3 addins/word/build_dotm.py` and `python3 addins/powerpoint/build_ppam.py` using existing dependencies; run `python3 -m unittest discover -s tests/python -p 'test_*.py'`; verify packaged sources match `.bas` and Ribbon/CFB tests pass without using `--ui-only` for VBA changes.
- [x] 9.3 Run the native matrix on Word Windows, PPT Windows, WPS Writer Windows/Linux and WPS Slides Windows/Linux using fixture copies; verify applicable ST/BL/RB/SE/SV/CO cases per cell and record OS/app build, evidence and untested cells; leave the task incomplete while required hosts remain unavailable.
- [x] 9.4 Save/reopen DOCX/PPTX copies and inspect content, OLE/editability, carrier fonts, stored baselines, shape counts, clipping and original slides/links; verify native BL05/RB09/CO02/CO03 without modifying source fixtures or inferring baseline parity from mocks alone.
- [x] 9.5 Run FU01 case-sensitive metadata/missing-Tags/PPT-WPS interoperability probes and FU02 single-oversized-item/UTF-8 probes; verify recorded results or explicit limitations and separate follow-up work with reproduction/acceptance criteria, without claiming these defects are fixed in this change.
- [x] 9.6 Re-read `.agents/skills/eqntide-precommit/SKILL.md`, review the scoped diff and run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`; verify all four exit successfully with zero warnings.
- [x] 9.7 Run `node scripts/checks/check_addin_scripts.js`, `npm test --prefix tests/wps`, the Python suite from 9.2 and `git diff --check` against the final state; verify no new regressions after package rebuild/cleanup, retaining successful Rust checks when code has not changed again.
- [x] 9.8 Update coverage records and known limitations from actual results and run `openspec validate harden-office-addin-mutations --strict`; verify every requirement/scenario maps to a case/test or native evidence and do not claim completion while recovery/native criteria remain unmet.

## Workflow follow-up

- Start implementation from this checklist when the user requests apply; creating this plan does not start implementation.
- Create separate metadata-compatibility and byte-budget changes from FU01/FU02 after collecting evidence; add group traversal only when separately requested.
- Archive after implementation, checks and acceptance are complete; archiving is outside the tracked implementation checkboxes.
