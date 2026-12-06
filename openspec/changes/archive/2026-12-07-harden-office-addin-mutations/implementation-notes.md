# Implementation handoff

The implementation, automated verification, and live native acceptance across **all
six target environments** (**Microsoft Word Windows**, **Microsoft PowerPoint Windows**,
**WPS Writer Windows**, **WPS Presentation Windows**, **WPS Writer Linux**, and
**WPS Presentation Linux**) are complete, with **16 real native issues** discovered,
fixed, covered by regression tests, and re-verified live. This change has **63/63**
completed tasks and is ready for user review and archiving.

## Completed implementation

- Writer/Word retain originating stories, source bounds and continuation ownership.
  Navigation no longer normalizes unrelated prose baselines. Word rollback tracks
  explicit story-local prefix/suffix spans, handles collapsed caret rollbacks and
  atomic table end-of-cell markers (`vbCr & Chr$(7)`), and uses equation-core XML
  signatures so saving an unchanged equation succeeds cleanly.
- Replacements capture rich source or supported text properties, stage presentation
  shapes before deletion and verify actual host outcomes, including position,
  rotation (applying flips before final rotation and checking modulo-360 angular
  delta), flips and stacking order after host calls. Recoverable failures continue;
  conflicts and uncertain recovery stop with partial counts and clean up unused
  temporary batch files.
- Failed recovery retains one detached WPS snapshot for 15 minutes. Native macros
  attempt explicit UTF-8 recovery exports (with `On Error GoTo -1` cleanup guards
  and closed-stream checks) and release runtime source references.
- WPS action generations own health/open/wait callbacks (accepting both the Rust
  bridge `"opened"` and legacy `"ok"` open responses), retries, cleanup, cold-start
  token refresh, momentary-null `WindowDeactivate` tolerance, and busy state.
  Word/PPT protect shared state against re-entry through `DoEvents`, refresh cached
  bridge tokens on 401/403 or restart, fail fast on non-auth 4xx `/session/open`
  errors, and probe `GET /session/{id}` periodically during long waits.
- Source snapshots, owner/shape/story checks, raw-text span checks (supporting
  interior spaces like `$ x + 1 $`), and strict snippet response IDs prevent stale
  results from replacing changed or ambiguously relocated targets. Identical text
  elsewhere is not a replacement target. Writer equation anchors are retained
  before request dispatch, including when a fresh equation wrapper must be read.
- Slides uses one generation-owned startup path and explicit MathType policy.
  Unused conversion/target wrappers, Writer edit globals and duplicate continuation
  state, and unused Word/PowerPoint helpers are removed. Native PPT readiness probes
  remain bounded and authenticated while output stays MathType.
- Unsupported presentation groups (including grouped child shapes), linked objects,
  actions, animation targets/triggers, and advanced text effects are declined before
  opening the desktop editor or deleting sources, verified across native PowerPoint
  and WPS Presentation builds.

## Automated evidence

Recorded on 2026-12-06 from the final source/artifact state:

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | Passed, zero warnings |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed, zero warnings |
| `cargo test --workspace --all-targets --locked` | Passed, zero warnings |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` | Passed, zero warnings |
| Full Word DOTM and PPT PPAM builders | Passed; no UI-only build |
| Changed Python files: `python3 -m py_compile ...` | Passed |
| `python3 -m unittest discover -s tests/python -p 'test_*.py'` | Passed: 89 tests run, 4 Windows-only skips |
| `npm test --prefix tests/wps` | Passed, including 35 shipped-script syntax checks |
| Story / baseline / Writer recovery suites | 14 / 6 / 37 passed |
| Session harness / action lifecycle suites | 3 / 48 passed |
| Source validation / Slides recovery / collection suites | 36 / 36 / 8 passed |
| Existing Slides regression suite | 34 passed; other legacy Writer/Ribbon/caret suites passed |
| `git diff --check` | Passed |
| `openspec validate harden-office-addin-mutations --strict` | Passed |

Rust sources and Cargo inputs did not change after the four Rust checks. Mock and
package tests do not execute native Office/WPS APIs or compile VBA in the VBE.

## Prepared artifacts

| Artifact | Bytes | SHA-256 |
| --- | --- | --- |
| `addins/word/EqnTide.dotm` | 49,820 | `e6519b9da5f1143173b3444636314f94055737a71c4df88e167ebcc573ec0c43` |
| `addins/powerpoint/EqnTide.ppam` | 51,203 | `de1040034df1a8d173658ffd40c907cc469416684fbd693f58e8de6e3f637413` |

## Native acceptance summary

Full native results and Issues #1–#16 are recorded in
[the consolidated checklist](../../../../docs/OFFICE_ADDIN_NATIVE_TESTS.md):

- **Microsoft Word (Win 10 22H2, LTSC MSO 2408 Build 16.0.17932.21140 64-bit):** Passed (`B1`–`B5`, `D1`–`D4`, `F1`–`F2`/`F5`–`F9`, `R1`–`R4`); fixed Issues #9–#11.
- **Microsoft PowerPoint (Win 10 22H2, LTSC MSO 2408 Build 16.0.17932.21140 64-bit):** Passed (`B1`–`B5`, `S1`–`S4`, `F1`–`F9`, `R1`/`R3`/`R4`, 34.5s snapshot probe); fixed Issues #12–#15.
- **WPS Writer & WPS Presentation (Win 10 22H2, 12.1.0.29681):** Passed (`B1`–`B6` incl. real 315s wait on both apps, `D1`–`D4`, `S1`–`S4`, `F1`–`F9`, `R1`–`R4`); fixed Issue #16 (HTTP 401/403 rotated `bridge.token` reload & retry in both `wps-docs` and `wps-slides`).
- **WPS Writer & WPS Presentation (Fedora Linux, 12.1.2.29182):** Passed (`B1`–`B6` incl. real 375s wait, `D1`–`D4`, `S1`–`S4`, `F1`–`F9`, `R1`–`R4`); fixed Issues #1–#8.

## Separate follow-ups

FU01/FU02 mock probes ran with `node tests/wps/probe_office_followups.js`.
[Follow-up records](../../../../docs/OFFICE_ADDIN_FOLLOWUPS.md) include observed
case/byte-budget limitations, native probe gaps and separate reproduction and
acceptance criteria. These defects are not claimed fixed by this change.
