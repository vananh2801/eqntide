# Product workspace refactor baseline

Recorded on 2026-12-04 before implementation, at revision
`e1938327e2e1a0a3423cac2a2908d3201c803e73` (Linux x64).
The only initial working-tree addition was the OpenSpec change.

## Verification results

| Check | Baseline result |
| --- | --- |
| `cargo fmt --all --check` | Pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Pass |
| `cargo test --workspace --all-targets --locked` | 634 passed, 4 intentionally ignored, zero failures |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` | Pass |
| `python3 -m unittest discover -s tests/python -p 'test_*.py'` | 59 tests, pass; 4 Windows-only skips |
| `npm test --prefix tests/wps` | Pass, including 32 Slides scenarios |
| `python3 scripts/assets/render_icons.py --check` | Pass: 31 desktop and 4 Ribbon icons |
| `cargo deny --all-features --workspace --locked check advisories licenses bans sources` | All four checks pass; existing duplicate-version warnings |

Machine-local logs, metadata, export hashes, and measurements are under
`target/refactor-baseline/`. They are verification evidence rather than source
fixtures. The original graph has three packages; editor depends on the root
engine and consequently includes `clap` and `tiny_http`.

## Contract inventory

| Boundary | Preserved behavior | Existing coverage |
| --- | --- | --- |
| CLI arguments | MathType default; `--to omml`, `-r`, `--to-omml`; conflicting/removed flags are usage errors; Auto or fixed 4-72 pt; jobs at least 1 | CLI target/font/jobs tests |
| CLI output | Exit 0 success/help/version, 1 execution or equation failures, 2 usage; normal output to stdout and errors/report locations to stderr | CLI conversion/diagnostic tests; help/version/usage regression added before extraction |
| Document conversion | Only canonical targets; missing input 404, invalid argument 400, cancellation 499, execution failure 500; absent output means in-place; preview `png` case-insensitive, otherwise EMF | Service document tests, bridge protocol tests, CLI and desktop batch tests |
| Snippet conversion | `auto`, explicit Flat OPC source hints, OMML/MathML/LaTeX and base64 sources; existing target aliases and detection order; invalid arguments 400, unsupported/parse failures 422 | Service and HTTP snippet tests, conversion matrix |
| Batch snippets | Input order preserved; each item isolated; unsupported items counted as skipped; bounded item count | Service and HTTP parallel-batch tests |
| LaTeX scan | Default/blank `delimited`, `caret`, `bare_check`; unknown mode 400; UTF-16 offsets, caret enclosure, escaped-dollar parity | Scanner and HTTP analysis tests |
| HTTP security | Loopback Host, trusted Origin, per-user token, body/concurrency/wait bounds; no document-mutation or arbitrary-launcher endpoint | Bridge security and removed-route tests |
| Session lifecycle | Correlation metadata defaults, insert/edit inference, long-poll completion, target/host restrictions, cleanup | Bridge session/diagnostic and desktop session suites |
| Worker protocol | `--batch-worker`; one JSON request with `items`, `target`, `font_pt`, `overwrite`, `timestamp`; JSON `Item` events include index/result and optional diagnostics | Desktop worker stdio/cancellation tests |
| Worker execution | Sequential files, parallel work within each document, explicit stop or parent EOF cancels, subprocess exit releases memory | Desktop batch tests and direct worker measurement |
| Persistence | Existing JSON keys/locations, clamping, legacy defaults, atomic writes, session values isolated from saved defaults | Desktop settings/session tests |
| Diagnostics | Per-action/session/run grouping; payload deduplication; directory override precedence; redaction; 50-bundle retention | Diagnostics, CLI, HTTP, and desktop tests |

## Host artifacts and lifetime

| Operation | Required result and lifetime |
| --- | --- |
| Document OMML session | Flat OPC/OMML without mandatory temp artifacts |
| Document MathType session | Flat OPC and EMF; PNG not required |
| Presentation MathType session | EMF/PNG and editable metadata |
| Picture snippet | EMF/PNG, dimensions, MathML/LaTeX |
| PPTX OMML snippet | PPTX plus existing OMML/metadata fields |
| Flat OPC MathType snippet | Packaged XML and metrics without an extra temporary EMF |
| `mathtype` alias | Flat OPC result; EMF path/metrics remain best-effort |

Session files survive response delivery and are removed with the owning session
or its expiry. Snippet files use the existing prefix/TTL cleanup. Invalid session
updates create no files. Partial picture failures remove newly written artifacts.
Relevant tests cover no writable temp directory, PNG size limits, host-specific
formats, target switches, expiry, and invalid sessions.

## Output and performance comparison

The export suite produced 1,236 files; SHA-256/size records are saved in
`target/refactor-baseline/export-hashes.json`. Deterministic MathML, OMML, OLE,
EMF, PNG and SVG samples can be compared directly. DOCX/PPTX comparisons inspect
ZIP entries, XML semantics and equation payloads while excluding volatile IDs or
archive metadata where relevant; a whole-archive checksum is not the criterion.

The existing ignored benchmark was executed from its cached debug test binary
under `/usr/bin/time -v`: 600 equations OMML to MathType EMF 828.3 ms, PNG
4,561.4 ms, and back to OMML 632.8 ms; mixed 600 equations to MathType
805.7 ms (retypeset) / 758.5 ms (preserve modern), mixed to OMML 379.8 ms;
CLI directory batch 64 x 12 equations 1,630.7 ms. Total wall time was 11.52 s
and maximum resident memory 147,052 KiB. These are local debug measurements,
not portable performance thresholds or isolated desktop-worker RSS.

A direct `eqntide-desktop --batch-worker` run on a synthetic 600-fraction DOCX
completed with 600 converted, zero skipped/errors, 0.43 s wall time, and
57,524 KiB maximum resident memory. Its request pipe remained open until the
worker exited, avoiding the intentional EOF cancellation path. The synthetic
input/output, original binaries, response and memory log are retained under
`target/refactor-baseline/` for equivalent post-refactor measurements.

## Environment limits

Windows runtime and real Microsoft Office hosts are unavailable on this Linux
baseline. Python installer tests use temporary profiles; WPS tests use mocked
host APIs. Their success does not establish actual Word/PowerPoint/WPS runtime
behavior. Record available real-host checks separately at final acceptance.

## Reproduction

Run the verification commands above from the repository root. Regenerate export
evidence with `cargo test -p eqntide --test export_verification -- --nocapture` and run the
existing workload with `cargo test -p eqntide --test perf_benchmark -- --ignored --nocapture`.
After package relocation, use `-p eqntide` for engine suites and the new CLI
package for CLI executable coverage. Use the same profile, machine and workload
for comparison, and investigate differences rather than comparing unlike builds.

## Workspace relocation milestone

All five packages resolve version `1.6.1` through workspace inheritance. The four Rust gates and native Linux workspace build passed after relocation; Python discovery passed 78 tests with four Windows-only skips, the full dependency audit passed, and the full-target architecture checker passed. A separate engine/editor build succeeded without GUI prerequisites. Windows resource compilation remains a Windows CI check; it was not executed on this Linux host. CI runs version validation only after installing Cargo. Local evidence is under `target/refactor-stage6/`.

## Engine modularization milestone

All four Rust gates and the native workspace build passed after splitting parsing, services, DOCX/Flat OPC, MTEF, font, arrow, and XML responsibilities. All 1,236 captured exports remain byte-identical to the original baseline. Arrow/enclosure and roundtrip sheets were inspected; formulas, accents, labels, and script placement remained consistent. Palette validation still covers 524 SVGs and the 2016x1232 atlas. Logs are under `target/refactor-stage7/`.

## Desktop modularization milestone

Module extraction and queue-entry ownership were checked independently, each retaining 239 passing desktop tests. Grouping live run state and reorganizing UI suites retained the same case count. All four Rust gates and the Linux workspace build passed (`target/refactor-stage8/`). Worker JSON and normalized archive contents are compared using the same baseline workload; GUI renderer selection is covered by tests, with interactive renderer/Office host smoke evidence reserved for final environment checks.

## Shared configuration and editor milestone

The four Rust gates, dependency audit, read-only version validation, and architecture checker passed after consolidating production directory identity and preference projections. Two focused configuration regressions cover original platform roots and byte-preserving reads of settings with unrelated/invalid appearance data. Editor tests retain all 28 original cases in behavior modules; revision mutation is private to editor operations. Local evidence is under `target/refactor-stage9/`.

## Add-in modularization milestone

All four Rust gates and the Linux workspace build passed. Python discovery passed 78 tests with four native-Windows skips. Both VBA artifacts were fully rebuilt and their source/Ribbon/module/CFB checks passed; Word retains ThisDocument plus EqnTideMacros, PowerPoint retains EqnTideMacros. WPS tests now load each actual entry page, check missing/reordered modules and the progress page, and preserve all host behavior/budget regressions (including 32 Slides scenarios). Recursive syntax checks cover 30 scripts. Package and disposable source-install tests compare nested script content; authenticated bridge/static resource regressions pass. Logs are under `target/refactor-stage10*`.

## Initial refactor acceptance (2026-12-04)

The final tree has three libraries under `crates/`, two applications under `apps/`, a workspace-only root, CLI as the default member, and inherited version `1.6.1` in every member. No compatibility facade, version bump, release tag, publish, commit, or real EqnTide/Office/WPS-profile installation was performed.

| Check | Final evidence |
| --- | --- |
| Rust format / Clippy / tests / rustdoc | All four gates passed with warnings denied where supported; all five packages included. 648 tests passed, five ignored by default. |
| Architecture / dependency audit | Full-feature, all-target declaration checker passed; advisories, licenses, bans and sources passed. Existing duplicate-version audit notices remain. |
| Python | 78 collected: 74 passed, four native Windows batch tests skipped on Linux. Compilation passed for scripts, builders, shared helpers and tests. |
| WPS | All behavior/budget suites passed, including 32 Slides scenarios, actual entry order, missing/reordered dependencies and the auxiliary progress page. Syntax passed for all 30 shipped scripts. |
| Generated assets | 524 palette SVGs, sprite atlas, 31 desktop icons, four Ribbon icons, five brand PNGs and seven ICO sizes passed. |
| Workflow / shell | actionlint 1.7.7, YAML parsing and Bash syntax checks passed. |
| Output equivalence | All 1,236 captured exports are byte-identical; worker JSON and 1,203 normalized DOCX ZIP entries match the original. Arrow/enclosure and roundtrip sheets were inspected during engine extraction and remain byte-identical in the final tree. |
| Native products | Release Linux x64 ELF and cross-built Windows x64 PE CLI/desktop binaries built; Windows resource section verified. |
| Distribution | TAR.GZ, DEB, RPM and NSIS Setup built for both `1.6.1` and `1.6.1-beta.1`; both release asset-set validations and installer archive-integrity checks passed. All four add-ins and nested WPS scripts verified against source. |
| Staged runtime | Both Linux binary versions ran from an extracted archive. A real staged bridge started from `/` with temporary HOME/XDG directories and an unused port, authenticated `/target`, and served both hosts' nested scripts. |
| Disposable installation | Source-copy and staged session install/refresh/uninstall tests passed in temporary Linux profiles, preserving unrelated registrations. System service/browser registration effects are isolated or mocked by those tests. |

### Performance comparison

The first final benchmark overlapped release linking and was slower; it is retained as a contention example, not a regression claim. An isolated rerun after packaging completed gave:

| Cached debug workload | Original baseline | Final isolated |
| --- | ---: | ---: |
| 600 OMML -> MathType EMF | 828.3 ms | 779.5 ms |
| 600 OMML -> MathType PNG | 4561.4 ms | 4525.2 ms |
| 600 MathType -> OMML | 632.8 ms | 511.3 ms |
| Mixed 600, retypeset on / off | 805.7 / 758.5 ms | 724.0 / 631.9 ms |
| Mixed 600 -> OMML | 379.8 ms | 302.3 ms |
| CLI 64 x 12 equations | 1630.7 ms | 1500.5 ms |

A sequential rerun of the preserved original worker executable and final worker on the same 600-equation input measured 0.44 s / 56,820 KB versus 0.42 s / 56,944 KB maximum RSS. Both produced the same normalized payload. These are local observations rather than portable performance guarantees.

### Package labels and review artifacts

Base Cargo versions remain `1.6.1`. Stable DEB/RPM versions are `1.6.1` / `1.6.1-1`; beta versions are `1.6.1~beta.1` / `1.6.1-0.beta.1`. Installer display/filenames use the corresponding stable or beta label. Eight generated packages and Windows staging trees are under `target/refactor-final/packages/`; logs, package metadata, architecture metadata and a temporary-index diff review are under `target/refactor-final/`. The real Git index was left unchanged.

Cross-build output contains nonfatal Microsoft CRT missing-PDB (`LNK4099`) messages; RPM output retains existing metadata advisories. These do not occur in the four warning-free Rust workspace gates. Both product builds and all package commands exit successfully.

### Runtime and platform limits

Windows executables/Setup were cross-built and inspected on Linux; Windows native execution, registry changes, PowerShell parsing and the four native `cmd.exe` tests were not run locally and remain Windows CI/manual checks. Word and PowerPoint are unavailable on this host. WPS Writer/Slides binaries are installed, but supported native UI automation is unavailable in this session, so real Ribbon insert/edit/save/toggle flows were not exercised. The WPS suites are mocks and structural checks, not host-runtime proof. Desktop batch conversion was exercised through real worker processes and the 239 desktop regressions; interactive software/WGPU/Glow startup was not manually exercised. No unavailable manual check is represented as a runtime pass.

README, architecture/testing guides, agent instructions, repository skills, workflows, test runners and asset tooling were reconciled with the final paths, ownership and version source. Strict OpenSpec validation passes; the change remains active for review before an explicitly requested archive.

## Post-refactor validation (2026-12-05)

The user subsequently tested the Linux applications and WPS add-ins. Writer
testing exposed two gaps in Toggle TeX: freshly imported EMBED fields were not
discoverable until reopening the document, and repeated document-wide object
lookups stalled larger selections. These have been corrected and verified with
the user in WPS Writer. WPS Slides uses its separate shape/metadata path; the user
also confirmed that its current functions remain operational.

Writer discovery now uses Code/Result bounds without requiring hidden field
characters in Range.Text. It prefers complete local field collections and bounds
document fallbacks to the selected neighborhood. Imported packages carry their
formatting before insertion, avoiding global shape lookup when the host has not
indexed the new object. Regression coverage includes unsaved fields, protected
selection boundaries, malformed wrappers, and eight host-call-budget scenarios
with 2,000 objects.

Observed live Writer batches of 25 equations took 457 ms to convert to LaTeX and
551 ms to convert back; discovery took 46 ms and insertion shape lookup took 2 ms.
These are batch timings from this Linux host, not general performance guarantees.
The user confirmed that both directions feel smooth. Managed WPS profile scripts
were updated with backups during this later debugging work; this was separate
from the initial refactor acceptance above.

Current verification evidence is under `target/wps-performance-gates/`:

- All four Rust workspace gates pass: 648 tests pass, five remain intentionally ignored.
- Python discovery collects 79 tests: 75 pass and four native Windows tests are skipped.
- WPS syntax and behavior suites pass, including eight collection-budget tests and 32 Slides scenarios.
- The five-package architecture check, engine/editor check, dependency-policy checks, and strict OpenSpec validation pass; all 101 implementation tasks are checked off.
- The latest Linux TAR.GZ/DEB/RPM and Windows Setup under `dist/*/1.6.1/` contain the corrected Writer scripts, verified against source after packaging.

Windows native execution, Word/PowerPoint runtime behavior, and interactive
Windows install/upgrade/uninstall remain unverified locally. Build and structural
checks do not establish those runtime results. The implemented change
(`2026-12-05-refactor-product-workspace`, preserved in Git history at tag
`v1.18.0`) was archived after syncing its release-packaging and
workspace-dependency-policy deltas. All 101 tasks are
complete and all 36 main specs pass strict validation. This evidence records local
validation before the final commit series; tagging and publication are separate
release operations.
