# Design

## Context

See `proposal.md` for motivation and scope. This change spans multiple modules across four hosts, asynchronous state and document recovery, so it requires a separate design.

### Existing evidence

| Current path | Observation | Verification level |
| --- | --- | --- |
| Writer `replaceEquationWithLatex` | Reconstructs `doc.Range(start,end)` even though discovery retains the source story | A mock with matching header/body offsets replaced body content |
| Writer `onWindowSelectionChange` | Resets ordinary characters with `Font.Position != 0` | A mock changed intentional `+3pt` positioning to `0` |
| Writer `insertMathTypeAtDocRange` | Single/Edit paths delete first; restoration requires `batch` | A failed-import mock lost `$x$` |
| Word `ReplaceWordOMathWithLatex` | Deletes math before writing text | Risk identified in source; native failure injection required |
| PowerPoint `ApplySessionReadyResult` / `ReplacePictureShapeWithLatexTextbox` | Deletes the source before creating a replacement | Risk identified in source; native failure injection required |
| Slides `openSessionAndWait` | Open callbacks do not check the generation | A mock let late response A take over the session and abort B |
| Slides `spanReplacer` | Deletes at old offsets without checking source content | A mock changed `$x$ tail` to `abc tail` and still deleted `abc` |
| Both WPS `WaitSession` implementations | Send one `timeout=300` request without rescheduling | A mock timeout ended the wait |

The WPS suite and 17 Word/PowerPoint Python tests passed during the review. Python tests validate packages, Ribbon definitions and source contents; they do not establish correct macro behavior in Office. The exploratory mocks ran only in memory and must become committed regression tests during implementation.

### Module boundaries

- WPS retains ordinary scripts loaded through `index.html`; `main.js` remains the Ribbon wrapper. Add `wps-docs/scripts/story.js` after `document.js` and `mutation.js` after `story.js`; add `wps-slides/scripts/mutation.js` after `host.js`. Update predecessor registration and entry tests together. Helpers must not call host APIs during script loading.
- VBA retains the existing two standard modules, using private types/helpers within each `.bas` and preserving public Ribbon names. Do not introduce a framework shared between COM and JavaScript.
- Existing bridge `/session/open`, `/wait`, `/cancel`, `/analyze/latex`, conversion and diagnostic endpoints cover the core scope. No wire-schema change is needed.

## Goals / Non-Goals

**Goals:**

- Every mutation verifies its owner, story/slide instance, target and source before changing content.
- Host failures do not silently lose source content or report false success.
- Baseline and continuation correction belongs only to the successful transaction.
- Each action commits at most once; old callbacks cannot modify newer action state.
- Each milestone has its own regression cases and acceptance criteria, ordered as story, baseline, rollback, session, source validation and simplification.

**Non-Goals:**

- Changing baseline coefficients, depth or rendering; enabling presentation OMML; using the clipboard; or importing new slides.
- Adding recursive group traversal, rebuilding arbitrary animations or redesigning metadata in this change. Decline targets that cannot be preserved before mutation.
- Fixing case-sensitive metadata and UTF-8/single-item byte budgets within the core milestones. Probes and explicit follow-up outputs are included at the end of the matrix; do not report these defects as fixed when the core work is complete.

## Decisions

### 1. A target context retains the actual owner and story

Each target retains the following action-scoped data: `actionId`, generation, document/presentation handle and identity, story/slide owner, source range/shape handle, target kind, source signature, continuation font and transaction state. Offsets are coordinates within a verified owner only.

For Word/Writer, helpers create subranges from `sourceRange.Duplicate` or the root range of that specific story, then use `SetRange`. Replace reconstruction through `doc.Range` in discovery fallback, trimming, suffix reads, insertion, replacement, formatting, cursor placement and recovery. Growth/shrinkage measurements use that story's length, never `doc.Content.End` for a non-main story.

`StoryType` is insufficient: two section headers, footnotes or textboxes can share a type and offsets. Retain the story instance and use the owner chain, `InStory` or an equivalent API where available. Recognize linked section headers through the actual shared story exposed by the host rather than inferring identity from a section number alone.

Document identity prioritizes a live handle and verifiable host identity. `FullName`/`Name` are supporting data and cannot establish that a closed and reopened document is the original instance. Fresh wrappers for the same document remain valid when the owner and target are verifiable; Save As does not invalidate an action if that identity remains intact. If owner/story identity cannot be established, skip safely with a short explanation.

For Slides/PPT, retain the presentation, slide handle/SlideID and shape ID/handle; do not substitute a shape name or `currentSlide()` for a lost owner. Switching slides within the same presentation does not redirect the target; switching presentations or closing the owner invalidates the action. Switching active documents also invalidates Writer/Word actions.

**Rejected alternatives:** fixing only discovery's `StoryType` checks or adding offsets to the body range; both still permit changes to the wrong story.

### 2. Apply baseline correction at commit

- Retain the baseline encoded in the package and persisted carrier-run fonts; preserve `-round(depth_pt * 2)`.
- Remove normalization of arbitrary text/paragraph baselines from selection/document events. Selection events retain Ribbon duties; action-related events invalidate actions only where the host contract supports that interpretation.
- Remove or restrict post-import cleanup that changes following characters and paragraph marks solely because their position is nonzero. Snapshot suffix/paragraph formatting before mutation; correct only content added by import or an EqnTide-caused defect that can be established, preserving pre-existing content.
- After commit, restore the continuation caret to a normal baseline and restore family, size, bold and italic from the snapshot. Do not apply that snapshot to a highlighted selection, another document or a failed operation.
- Navigation, save and reopen rely on persisted carrier-run properties. Do not retain indefinite global cleanup authority for caret re-entry.

**Rejected alternative:** checking `Position < 0` or proximity to an equation in a global handler. Intentional lowered text near equations would still produce false positives.

### 3. Replacement is a short transaction with explicit phases

```text
captured --> validated --> prepared --> mutating --> verified --> committed
                 |             |           |            |
                 v             v           v            v
              rejected      discarded   recovering <-- failed
                                            |
                                  +---------+---------+
                                  v                   v
                               restored       recovery_required
```

Only `committed` increases converted counts. `restored` increases failed/skipped counts but allows other items to continue. `recovery_required` stops the batch; never retry mutation against an uncertain range. Record phases before calling APIs that can throw, because a host can change content before reporting an error.

Capture a snapshot per item immediately before mutation and release it after commit or recovery. Text snapshots need rich formatting; equations need complete Flat OPC/OMML/OLE content. Retain prefix/suffix guards in the same story, fonts and the shape properties actually affected by the path. Do not snapshot the entire document or scan full collections for every item.

#### Word and WPS Writer

- Preflight payload validity, target editability, bounds and snapshots before deletion.
- Prefer a single replacement import into a verified range where supported. Retain the Linux collapsed-import workaround when required by tests/native behavior, but perform deletion and insertion within one transaction with a rich-source snapshot.
- Single Toggle, Insert replacing a selection and Edit follow the same recovery principles as batch operations. OMML-to-LaTeX must also restore the container if math deletion succeeds but text insertion fails.
- After import failure, inspect actual range/story state and guards to distinguish no-op, deleted and partially inserted states; restore only transaction-owned content. Do not insert raw source a second time when it was never deleted.
- Native Undo is a recovery path only when the record belongs exclusively to the transaction, no user edit intervened and earlier committed items remain intact. Never invoke global Undo based on assumptions.
- Do not call `DoEvents` or yield the event loop between deletion and recovery. Yield only between completed items or groups.

#### PowerPoint and WPS Slides

- Create a replacement picture/textbox before deleting its source. Verify the new shape, required content/metadata and placement before commit; retain the existing PNG fallback when EMF insertion fails.
- Preserve the source during preparation; the staged replacement exists temporarily within the critical section. If source removal fails or does nothing, remove the stage and verify the source. Exceptions after partial deletion enter recovery rather than being treated as no-op.
- PPT `InsertPictureEquation` must return a handle instead of being only a `Sub`, allowing callers to manage rollback, metadata and cleanup. Do not use `deleteShapeQuietly` for required commit steps.
- Failure restoration must preserve source transforms, z-order, hyperlinks, animations and group membership. If the host cannot preserve a special target, decline destructive editing before mutation and explain the missing capability. Do not claim to restore shape identity by creating another shape with the same name.
- Optional Select/UI-refresh errors after verified replacement do not trigger rollback or source reinsertion. Separate required mutation errors from best-effort UI work.
- Release temporary artifacts when the transaction no longer needs them. Stale callbacks must not delete files belonging to an active session; never log tokens or entire XML payloads.

**Rejected alternatives:** merely adding `try/catch`, restoring plain text only or undoing the entire batch. These do not preserve formatting, objects or independent edits.

### 4. Create session/action state at click time

```text
opening --> waiting --normal timeout--> waiting
               |
               v
             ready --> applying --> applied

opening/waiting/ready --> cancelled | superseded | invalidated | failed
```

- WPS creates generations before health checks, analysis and `/session/open`. Every callback checks its context and generation before changing state or initiating mutation.
- New Insert/Edit actions immediately supersede older contexts and abort old requests/waits where possible; if an older open later returns a session ID, cancel that specific session and discard the result.
- An older wait callback cannot set `g_currentWaitXhr = null` for a newer request. Use request ownership and single settlement for readyState/abort/timeout races.
- Allow only one Toggle batch per host runtime. While a batch runs, new Insert/Edit/Toggle actions do not interleave mutations and receive a short busy notice. A new Insert/Edit action may supersede an older editor session before mutation starts.
- VBA uses a module-level busy guard for Insert/Edit/Toggle and a single cleanup path covering success, cancellation and errors. Prevent nested macros through `DoEvents` from overwriting shared HTTP/target state.
- Closing the owner or switching the active document/presentation makes the action terminal. Use verified host events and always revalidate in callbacks; do not rely on an event named `DocumentChange` to infer every text edit.
- Once `applied`, duplicate ready callbacks are no-op. Clear continuation, source snapshots, timers and request references owned by that context.

**Rejected alternative:** checking only `g_currentSessionId` in the wait callback, because the race exists before open returns an ID.

### 5. Distinguish normal long-poll timeout from transport failure

Both WPS hosts use named constants: `SESSION_WAIT_TIMEOUT_SECONDS = 300`, `SESSION_WAIT_XHR_TIMEOUT_MS = 315000`, `MAX_SESSION_TRANSPORT_RETRIES = 3`, with backoff at `250/1000/2000 ms`. Normal server timeout does not consume the retry allowance; schedule the next wait through the event loop after checking the context. Keep at most one wait active.

Retry HTTP 0, network failures and client timeouts within the configured limit; valid responses reset consecutive transport failures. Cancellation, supersession, malformed JSON, invalid statuses, 401/403 and terminal errors finish the action with appropriate diagnostics. After retry exhaustion, clear local context, cancel the owning session best-effort and notify the user; preserve source content.

The bridge currently returns `status=timeout` for both wait timeout and missing session IDs. After normal timeout, query `GET /session/:id` before another wait to distinguish a live session from expired/404/cancelled states. If the snapshot is already `ready`, still obtain the result through `/wait` using the existing contract. Do not change server TTL or the wire protocol. Use a fake clock rather than waiting five real minutes in CI.

### 6. Validate source content before every mutation

- Capture source content at click/discovery: raw text/rich snapshots, the full verified field span or an equation signature; Insert retains the original anchored caret/selection rather than reading the current selection on Save.
- Text: use a live range only while its owner and content remain correct. Slides offsets are usable only while the container snapshot still matches; stop after text changes rather than searching elsewhere for an identical formula. Detect equal-length edits too.
- Equations: compare equation content rather than complete Flat OPC with unstable rId/part IDs; reuse Writer's existing signatures and retain mixed OMML/MathType two-phase coverage.
- Insertion caret: moving the selection does not redirect insertion. If the host cannot maintain a trustworthy anchored caret after editing, decline Save rather than inserting at a new caret.
- Recheck after asynchronous responses, before preparation and immediately before commit if preparation can yield. Critical sections do not yield; external source conflicts stop the action instead of applying old results to new content.
- Deleted shapes, changed metadata/source and changed owners invalidate targets. A moved/resized shape with unchanged source may use current geometry if its handle/owner remains verifiable; do not use stale geometry to modify another shape.
- Missing/duplicate batch IDs are response errors for the affected items; do not apply another result by falling back to array indexes. Preserve reverse-order mapping and count each target once.

**Rejected alternatives:** checking only document length, relying only on wrapper equality or finding the first formula with matching raw text.

### 7. Simplify after behavior regressions pass

| Area | Planned change | Behavior to preserve |
| --- | --- | --- |
| Slides `bridge.js` | Remove `convertSnippet()` if a repository-wide caller check still finds no uses | Retain active bulk endpoints and diagnostic helpers |
| Slides `getTargetMode` and `editing.js` | Remove the callback wrapper that always returns MathType and consolidate nested health checks into one generation-owned step | Preserve cold start, authentication and editor-window behavior |
| PPT `QueryBridgeTargetMode` | Replace constant-mode plumbing with an explicit MathType policy | Preserve the OMML restriction |
| PPT `WaitForBridgeTargetMode` | Extract a readiness probe with bounded retries; retain actual cold-start waiting | Preserve token refresh and startup timing |
| PPT `editKind <> "mathzone"` | Remove the dead branch after checking every `editKind` assignment | Preserve native OMML detection and unsupported notices |
| Writer global edit offsets, source handle and continuation | Consolidate into action contexts; remove old globals after all callers migrate | Preserve full-field spans/U+200C and valid fresh-wrapper behavior |
| Word `FlushWordOMathBatch` | Remove unread range/start arrays and parameters only if the new transaction no longer needs them | Retain range state needed for rollback |
| Comments/tests | Correct misleading comments and replace assertions tied only to old helper strings with appropriate contract/package tests | Preserve Ribbon entry names, VBA topology and shipped script order |

Do not merge the two WPS hosts into a shared runtime or change frameworks/builders beyond package and test needs.

### 8. Case matrix and expected outcomes

Each case compares before/after content, relevant formatting, source/replacement counts, owner/story, summaries and diagnostics. Mocks store body/header/footer/text-frame content separately rather than mapping every `Range` to one buffer. New suites load the same entry order as the product and do not copy implementation logic into tests.

| ID | Case | Required outcome | Verification |
| --- | --- | --- | --- |
| ST01 | Header/body with matching offsets | Only the target story changes; body stays intact | Writer mock + Word/WPS native |
| ST02 | Two section headers with matching StoryType/offsets | Correct story instance, including linked headers | Writer mock + native |
| ST03 | Footer, footnote/endnote and two textboxes | Correct owner or safe skip; no body fallback | Writer mock + native |
| ST04 | Missing/throwing/stale story wrappers; recovery within a story | No incorrect mutation; recovery uses the original story | Writer mock + native |
| ST05 | Paragraph/table/end-of-story boundaries, full EMBED + U+200C | Preserve paragraph/cell boundaries and field delimiters | Writer regressions + native |
| BL01 | Ordinary text at +3pt/-3pt without equations | Navigation/events preserve formatting and dirty state | Writer mock + native |
| BL02 | Ordinary subscript/superscript and intentionally formatted paragraph marks | Preserve text, typing format and paragraph formatting | Writer mock + native |
| BL03 | Insert/Edit/Toggle at 72pt, equation changed to 24pt | Equation uses 24pt; continuation uses 72pt and normal baseline | Existing/new tests + native |
| BL04 | Raised/lowered text after an equation; mixed bold/italic | Do not normalize the existing suffix | Writer mock + native |
| BL05 | Left/right navigation, paragraph changes, save/reopen before further typing | Preserve carrier fonts and equation depth | Existing tests + native |
| BL06 | Cancellation/failure/supersession/document switch; missing shape handles | No leaked cleanup/continuation; successful imports remain successful | Writer mock + native |
| RB01 | Payload/range/protection preflight failure | No Delete or destructive staging | All applicable hosts |
| RB02 | Delete succeeds; InsertXML/text insertion fails | Restore rich source/OMML/OLE; do not increase converted count | Writer mock + Word/WPS native |
| RB03 | API no-op or partial mutation followed by an exception | Inspect actual state; no lost or duplicate source | WPS mocks + VBA native |
| RB04 | EMF fails and PNG succeeds; both fail | One replacement or the intact original | Slides mock + PPT/WPS native |
| RB05 | AddPicture/AddTextbox succeeds; source Delete fails or does nothing | Remove the stage; preserve the source | Slides mock + native |
| RB06 | Restoration also fails; stage cleanup also fails | Stop the action, report recovery required and avoid false success | Failure injection + native |
| RB07 | Three items: success/restored failure/success | Two converted, one failed; no Undo of earlier success | WPS mock + Word/PPT native |
| RB08 | Select/refresh fails after verified commit | No duplicate restoration or reclassification as failed replacement | WPS mock + native |
| RB09 | Independent user edit before a transaction; Undo/Redo after the action | Recovery preserves user edits; native Undo scope is recorded | Native |
| SE01 | Click A/B; health/open responses arrive out of order | B stays current; cancel A without aborting B's wait | WPS deterministic callbacks |
| SE02 | Duplicate ready callbacks; delayed abort callbacks | At-most-once commit; do not clear newer requests | WPS deterministic callbacks |
| SE03 | One/multiple timeouts before Save after five minutes | Sequential polling, one active wait and one insertion | Fake clock + native smoke |
| SE04 | Cancellation just before/after timeout or during backoff | No polling/mutation after the context becomes terminal | Fake clock |
| SE05 | Three transport retries; invalid JSON; 401/403 | Explicit error, cleared state and intact source | WPS mocked XHR |
| SE06 | Server expires a session but `/wait` returns timeout | Snapshot 404 terminates polling | WPS mocked bridge |
| SE07 | Owner switch/close/reopen with the same name; fresh wrappers; Save As | Distinguish instances; preserve valid wrappers without modifying a new owner | WPS mock + native |
| SE08 | VBA re-entry through DoEvents; WPS clicks during a batch | Busy guards preserve context and cleanup | WPS mock + Word/PPT native |
| SV01 | `$x$ tail` changes to `abc tail` | Preserve `abc`; insert no picture | Slides mock |
| SV02 | Text inserted/deleted before the target, moved caret and identical formulas | Use only the verified live target; no mistaken relocation | All applicable hosts |
| SV03 | Changed equation; deleted source shape or changed owner | Stop with a source conflict; preserve new content | WPS mock + native |
| SV04 | Move/resize a shape with unchanged source; switch slides in one deck | Correct captured slide/shape and valid geometry | Slides mock + PPT/WPS native |
| SV05 | WPS rewrites rId/part IDs; interleaved OMML/MathType | Stable signatures; convert every valid target | Existing/new Writer tests |
| SV06 | Reordered batch results or missing/duplicate IDs | No mismatched results or duplicate application | WPS mock + VBA response cases |
| CO01 | 422 + ordinary image + supported formula + native OMML | Isolate 422; preserve ordinary images and presentation OMML | Existing suites + native |
| CO02 | Failure with groups, scaling, rotation, z-order, hyperlinks and animations | Preserve the original or decline before mutation; no expanded group traversal | Native + Slides mock |
| CO03 | Clipboard, scroll, selection and outside-equation visibility | Preserve clipboard contents, refresh workarounds and bounded lookup | Existing suites + native |
| CO04 | Escaped dollars, Vietnamese text, surrogate pairs, CRLF and adjacent delimiters | Correct UTF-16 spans and reverse replacement order | Existing/new suites |
| FU01 | Uppercase/missing Tags; AlternativeText between PPT and WPS | Record actual case-sensitive round-trip behavior and create follow-up work for mismatches; do not claim a fix | PPT/WPS native probe |
| FU02 | One item exceeds the cap; Unicode UTF-8 near the cap | Record request bytes/responses and affected scope; define byte-budget follow-up work | Mock/bridge probe |

FU01/FU02 are probes with results recorded in the native checklist, not expected-failure tests added to the common suite. Never use xfail to conceal core defects under repair. Parameterize ST/RB/SE/SV cases for single/batch actions and both directions wherever those paths exist.

### 9. Implementation order and milestone gates

| Milestone | Scope | Dependencies | Exit criteria |
| --- | --- | --- | --- |
| M0 | Multi-story harness, snapshots/failure injection and deterministic XHR/clock | None | Reproduce audit failures through behavior assertions |
| M1 | Story contexts and all range consumers | M0 | ST01-ST05 pass without main-story regressions |
| M2 | Baseline ownership and continuation | M1 | BL01-BL06 pass; stored equation positions remain unchanged |
| M3 | Transactions/rollback in Word, Writer, PPT and Slides | M1-M2 | Applicable RB01-RB09 coverage passes; single and batch paths share the contract |
| M4 | Session generations, re-entry, normal timeout and transport retry | M3 | SE01-SE08 pass; one active wait and at-most-once application |
| M5 | Source identity/signatures and result mapping | M4 | SV01-SV06 pass; source conflicts cause no mutation |
| M6 | Simplification, native matrix, packages and quality gates | M1-M5 | CO01-CO04 pass; FU results/limitations are recorded; packages match source |

Add regressions immediately before each milestone's fixes rather than deferring all tests. Review may proceed by milestone; do not implement M4/M5 before M3 merely because they touch the same files. Introduce basic story/rollback context fields in M1/M3 and complete generation handling in M4.

## Risks / Trade-offs

- [The host lacks story handles or complete recovery support] -> Skip safely before destructive mutation; record host/build and missing capabilities instead of substituting body ranges.
- [COM/WPS changes content before throwing] -> Keep a phase journal, source snapshots and post-mutation checks; uncertain state requires recovery intervention.
- [Rich XML snapshots consume memory] -> Keep them per item with bounded lifetimes, retain existing chunk/concurrency and local-lookup budgets, and avoid whole-document serialization.
- [Event semantics vary between WPS builds] -> Verify callbacks on native hosts and always validate source content rather than inferring edits from event names.
- [Staged pictures involve complex metadata/animation] -> Keep the source alive until commit; decline special targets when recovery cannot be guaranteed.
- [Source/package assertions depend on old helpers] -> Update them to the final contract after behavior tests pass instead of merely deleting assertions to pass CI.
- [A required native host is unavailable] -> Leave native tasks incomplete and mark the coverage manifest untested; Node/Python success alone does not establish native acceptance.

## Migration Plan

1. Implement M0-M6 and rebuild `.dotm`/`.ppam` after VBA changes; retain previous packages for native comparisons using document copies.
2. Run targeted suites at each milestone, then the repository's complete zero-warning fmt/clippy/test/rustdoc gates and Python/WPS suites. This change does not bump versions, tag or publish releases.
3. The native matrix covers Word Windows, PowerPoint Windows, WPS Writer Windows/Linux and WPS Slides Windows/Linux. Record application build, OS, single/batch path, fixture, outcome and evidence for every cell; mark unavailable hosts untested.
4. Save/reopen DOCX/PPTX copies to inspect content, shape counts, fonts, stored baselines, links/animations and Undo/Redo; preserve source fixtures. Record actual coverage/results in testing documentation or the PR rather than inventing passes in planning artifacts.
5. If a new add-in regresses, restore the previous package/version and reopen an original document copy. Reverting packages does not restore already modified documents; transaction recovery and fixture backups serve separate purposes.
6. Archive only after implementation tasks and required native acceptance complete or the user explicitly adjusts acceptance scope. Hand off metadata/byte-budget work with FU01/FU02 cases and evidence instead of silently marking it complete.
