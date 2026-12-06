# Proposal

## Why

Reviewing the four add-ins identified paths that can modify the wrong story, remove intentional baseline formatting, lose equations when the host rejects insertion, or apply results to a changed source or session. The existing WPS tests and 17 Word/PowerPoint package tests pass, but additional mocks reproduced story, baseline, rollback, session ordering, source-change and wait-timeout failures.

## What Changes

- Phase 1: retain the source document, story and range throughout Insert, Edit and Toggle; limit baseline correction to content owned by the EqnTide operation; replace content through verified transactions with recovery on failure.
- Phase 2: manage action and session lifecycles, reject stale callbacks and VBA re-entry, continue long-polling after normal timeouts, revalidate sources before mutation, and apply each result at most once.
- Add regression tests with failure injection, independent story mocks and controlled callback scheduling; define a native test matrix for Word/PowerPoint on Windows and WPS Writer/Slides on Windows/Linux.
- After behavior tests pass, remove redundant MathType wrappers, unused helpers, dead OMML branches and parallel state or parameters replaced by action contexts.
- Retain compatibility cases for groups, transforms, hyperlinks/animations, case-sensitive metadata and oversized payloads. Group support, metadata redesign and complete byte-budget fixes become explicit follow-up work with recorded results, separate from the priority fixes.

## Capabilities

### New Capabilities

- `office-addin-mutation-safety`: A shared contract for document, story and target identity, replacement transactions, recovery, current sessions, timeouts and source validation across all four hosts.

### Modified Capabilities

- `office-inline-equation-formatting`: Limit baseline correction to the owning operation and preserve intentionally raised or lowered text outside the EqnTide range.

## Impact

- WPS Writer: `scripts/{state,session,ribbon,formatting,document,commands,insertion,extraction,batch,latex_to_equation,replacement,equation_to_latex,toggle}.js` and new story or mutation modules where needed.
- WPS Slides: `scripts/{state,host,session,editing,insertion,conversion,toggle,bridge,batch}.js` and a new mutation module where needed; update script order in `index.html` when adding modules.
- Word and PowerPoint: `addins/{word,powerpoint}/EqnTide.bas` and `.dotm`/`.ppam` packages rebuilt from source, preserving public Ribbon callbacks and the existing VBA module topology.
- Tests: add focused WPS suites, update the package runner and packaged-source assertions, and document native testing and failure injection in `docs/TESTING.md`.
- Use existing bridge contracts without new endpoints or runtime dependencies. Preserve rendering algorithms, baseline coefficients and the OMML restriction in both presentation hosts.

Implementation order, decisions, cases and acceptance criteria are detailed in `design.md`; the implementation checklist is in `tasks.md`.
