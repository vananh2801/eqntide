# Tasks

Implement groups in order using the milestone dependencies in `design.md`. Each group includes its affected tests and documentation; the final group reconciles integration evidence. Rust API compatibility shims are unnecessary. Keep the existing VBA project/module topology. All tasks below describe future implementation and remain unchecked during planning.

At every completed code milestone run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`; fix every warning/failure before considering that milestone complete. Apply additional area-specific checks from the repository precommit and release skills when relevant.

## 1. Baseline and regression inventory

- [x] 1.1 Record the initial workspace status, package/dependency graph, and four Rust-gate outcomes; verify the baseline distinguishes existing failures from subsequent refactor regressions.
- [x] 1.2 Run Python, WPS, dependency-policy, and generated-asset checks and record outcomes; verify all applicable existing suites have a baseline result or an explicit environment limitation.
- [x] 1.3 Inventory CLI flags/defaults/exit codes/stdout/stderr, HTTP aliases/defaults/statuses/JSON, and worker messages using existing source/tests; verify representative success, validation, unsupported, cancellation, and I/O cases are documented.
- [x] 1.4 Capture the session/snippet artifact matrix, lifetime rules, settings projections, and diagnostics grouping; verify every affected contract is tied to an existing regression or a specific coverage gap.
- [x] 1.5 Run representative conversion/legacy fixtures and collect normalized XML/payload comparisons, available visual exports, timing, and worker-memory evidence; verify repeat runs account for volatile archive metadata.
- [x] 1.6 Add only missing boundary regressions needed for upcoming stages and update the testing guide with reproducible baseline commands; verify the focused tests and documented commands pass.

## 2. Transport-independent service contracts

- [x] 2.1 Introduce engine-owned input/output formats, document options, snippet/batch requests and results; verify they express existing CLI and bridge conversion capabilities without importing bridge types.
- [x] 2.2 Define typed service error categories independent of HTTP; verify tests distinguish invalid input, unsupported content, missing input, cancellation, and execution failures.
- [x] 2.3 Adapt bridge DTO parsing and error/status conversion to the new service contracts; verify wire aliases, defaults, optional metadata, response fields, and existing status codes with adapter regressions.
- [x] 2.4 Migrate document services and CLI option mapping without reducing math-font, fallback, preview, sizing, cancellation, or diagnostic support; verify representative conversions in both targets.
- [x] 2.5 Migrate snippet, batch, and LaTeX-analysis service callers; verify UTF-16 offsets, deterministic item order, isolated failures, and summary counts remain correct.
- [x] 2.6 Preserve per-entry-point font validation and input autodetection order; verify boundary-value, non-finite, alias, and ambiguous-input regressions against stage 1.
- [x] 2.7 Define narrow cross-boundary diagnostic/result APIs for bridge callers; verify successful compilation without exposing unrelated engine internals.
- [x] 2.8 Remove obsolete service-to-bridge imports and legacy contract wrappers; verify repository callers compile and an import review finds no reversed service dependency.
- [x] 2.9 Update service API docs and the architecture guide for the new ownership and run the milestone gates; verify warning-free rustdoc and the focused conversion/bridge regressions.

## 3. Bridge-owned artifacts

- [x] 3.1 Separate encoded output bytes/metrics from host-facing file publication; verify direct engine operations return results without creating add-in snippet files.
- [x] 3.2 Introduce bridge artifact publication with sibling staging and explicit ownership; verify completed artifacts are readable and failed publication exposes no partial files.
- [x] 3.3 Preserve document OMML, document MathType, presentation MathType, picture, and PPTX artifact requirements; verify the host artifact matrix including no-PNG and no-temp-directory cases.
- [x] 3.4 Preserve the current best-effort behavior of the `mathtype` snippet alias; verify its response fields and failure behavior against the stage 1 inventory.
- [x] 3.5 Attach published files to session lifecycle and snippet retention; verify paths remain valid for host consumption and are removed on cancellation/removal/expiry at the appropriate time.
- [x] 3.6 Handle partial multi-artifact failures and reject nonexistent sessions before writes; verify isolated filesystem tests find no newly orphaned files or invalid-session artifacts.
- [x] 3.7 Move buffers instead of cloning large payloads and retain selective generation; verify representative worker timing/memory and that unused output formats are not generated.
- [x] 3.8 Document artifact ownership and cleanup in affected module/testing docs and run the milestone gates; verify session, snippet, security, and stale-cleanup regressions pass.

## 4. Extract the CLI application

- [x] 4.1 Create `apps/cli` as package/binary `eqntide-cli`, move CLI modules, and add the crate safety boundary; verify `cargo check -p eqntide-cli` and `--help`/`--version`.
- [x] 4.2 Keep argument parsing, logging, terminal output, and exit dispatch inside the CLI package; verify successful conversions and exit codes 0/1/2 with stdout/stderr assertions.
- [x] 4.3 Keep `--server` using the current bridge location until bridge extraction; verify headless bridge startup and health/authenticated-request smoke tests.
- [x] 4.4 Move CLI unit/executable tests and separate CLI-oriented performance coverage from engine benchmarks; verify tests use the intended package or actual CLI executable.
- [x] 4.5 Remove root binary/CLI exports and move CLI-only dependencies out of `eqntide`; verify the engine/editor dependency graph no longer includes `clap`.
- [x] 4.6 Update workspace membership/default selection, lockfile, interim version validation, CI, and scripts for the added CLI package; verify locked workspace checks and release validation still pass before later relocation.
- [x] 4.7 Update README CLI build/test commands and remove stale Rust API examples; verify each changed command selects the new CLI package correctly.
- [x] 4.8 Run the milestone gates and CLI conversion/server regressions; verify stage 1 CLI behavior remains unchanged.

## 5. Extract the bridge library

- [x] 5.1 Move bridge code to `crates/eqntide-bridge` with its own manifest and safety boundary; verify `cargo check -p eqntide-bridge` with the intended engine dependency.
- [x] 5.2 Migrate CLI server mode and desktop runtime/session imports to the bridge package; verify both applications compile and can host or attach to the bridge.
- [x] 5.3 Remove engine bridge exports/dependencies and all obsolete namespace references; verify engine/editor no longer depend on `tiny_http` and all repository callers compile.
- [x] 5.4 Preserve HTTP authentication, origin/host validation, limits, long-polls, and removed-route behavior; verify the bridge security and protocol regressions in their new package.
- [x] 5.5 Preserve injected desktop-window callbacks, launch/URI handling, and child reaping; verify callback and launcher regressions without introducing a bridge-to-desktop package dependency.
- [x] 5.6 Repair bridge resource lookup for its new manifest directory with installed-resource precedence; verify source and staged resource tests from an unrelated working directory, including traversal and secret-file rejection.
- [x] 5.7 Update package membership, interim release validation, tests, CI, and bridge architecture docs for all five packages; verify release validation and focused Python/resource tests.
- [x] 5.8 Run the milestone gates and bridge artifact/session/diagnostic suites; verify the five-package dependency graph is acyclic and matches the design.

## 6. Relocate the workspace and centralize build metadata

- [x] 6.1 Move the engine to `crates/eqntide` and desktop to `apps/desktop`, updating all path dependencies; verify Cargo metadata lists all five packages at their intended locations.
- [x] 6.2 Make the root manifest workspace-only with CLI as default member and retain root build profiles/Windows CRT settings; verify default CLI and explicit workspace builds select the expected packages.
- [x] 6.3 Centralize version and suitable package metadata with inheritance in every member; verify metadata reports the same clean version for all five packages.
- [x] 6.4 Centralize shared dependency versions while preserving features and target conditions; verify locked metadata, headless library checks, and desktop dependency/feature regressions.
- [x] 6.5 Update embedded fonts/OLE/icon/atlas paths and desktop build resources/tag watchers; verify asset checks, executable version reporting, and Windows resource build checks.
- [x] 6.6 Move engine Rust integration tests and repair shared fixture/lockfile/manifest helpers; verify package-selected conversion, cross-conversion, export, and desktop tests from the new layout.
- [x] 6.7 Implement a shared read-only Cargo-metadata version resolver for packaging/release checks; verify valid virtual-root inheritance and clear failures for missing, invalid, explicit, or unresolved versions.
- [x] 6.8 Test member enumeration, including a new member, non-default desktop/library members, and broken declarations; verify validation never silently checks only the old manifest list.
- [x] 6.9 Preserve stable/prerelease resolution and DEB/RPM/installer labels using the inherited version; verify release-label tests and packaging dry/staging fixtures without creating a release tag.
- [x] 6.10 Add the metadata-based architecture checker under `scripts/checks/`; verify allowed edges pass and direct, indirect, and target-specific forbidden normal/build edges report their paths.
- [x] 6.11 Add checker fixture tests and CI/headless execution without GUI prerequisites; verify dev-only edges are handled separately and cross-target violations are not hidden by the host platform.
- [x] 6.12 Update affected workflows, Python tests, test runners, README, agent instructions, and precommit/release skills for the new paths/version source; verify commands, workflow validation, and Python discovery.
- [x] 6.13 Run the milestone gates, dependency audit, architecture checker, and native build checks available on the current platform; verify both binaries and staged resources can be found in the new layout.

## 7. Modularize the engine

- [x] 7.1 Extract reusable parsing and scanning into the engine `latex/` module and migrate callers; verify LaTeX roundtrips and UTF-16 scan regressions.
- [x] 7.2 Separate catalog lookup data from template construction and remove parser-to-builder coupling; verify catalog, template, and parser regression suites.
- [x] 7.3 Split LaTeX extensions into cohesive script/marker/environment/normalization modules; verify extended commands, prime/script rewrites, and representative roundtrips without algorithm changes.
- [x] 7.4 Split MathML-to-LaTeX serialization by structure responsibilities; verify cross-format and text/space fidelity regressions.
- [x] 7.5 Split remaining document/snippet/batch service orchestration into focused modules; verify transport-neutral service tests and both application adapters.
- [x] 7.6 Split oversized DOCX-to-OMML and Flat OPC modules by discovery/decoding/rewrite/diagnostics responsibilities; verify mixed-document, legacy, packaging, and bounded-input regressions.
- [x] 7.7 Split oversized MTEF template modules by structure family; verify legacy-v3/v5 decoding, encode/decode roundtrips, and legacy fixture outputs.
- [x] 7.8 Split oversized render arrow/font modules where responsibilities warrant it; verify font selection, geometry, and layout regressions plus relevant visual sheets.
- [x] 7.9 Audit XML, catalog, and other touched oversized production files for remaining mixed responsibilities and narrow exports; verify the resulting module boundaries and rustdoc without cosmetic rewrites of unrelated code.
- [x] 7.10 Update engine architecture/testing docs and run the milestone gates, conversion matrix, and relevant visual inspection; verify normalized output remains consistent with the baseline.

## 8. Modularize the desktop application

- [x] 8.1 Extract desktop event/payload types and startup/bootstrap concerns from `main.rs`; verify event delivery, repaint requests, argument dispatch, and startup tests.
- [x] 8.2 Keep renderer selection separate from application state and preserve software/WGPU/Glow behavior; verify selection regressions and available renderer startup smoke checks.
- [x] 8.3 Split batch model, selection/tree, and output policy into cohesive modules; verify independent selection state, timestamped hierarchy, overwrite, and output-action regressions.
- [x] 8.4 Split worker protocol, subprocess client, and worker loop while retaining the existing executable flag; verify JSON stdio, sequential files, per-document parallelism, stop, and memory-reclamation behavior.
- [x] 8.5 Replace parallel queue vectors with entries owning item/selection/outcome/output metadata in a separate change unit; verify add/clear/subset/tree/stop scenarios cannot desynchronize rows.
- [x] 8.6 Group batch run state within `App` without changing persistence or UI behavior; verify completion counters, run snapshots, and controls across success/failure/cancellation.
- [x] 8.7 Separate canvas painting, hit testing, caret/navigation, and selection geometry; verify canvas input, selection, zoom, and structural navigation suites.
- [x] 8.8 Split keyboard/command handling only where responsibilities require it; verify shortcuts, IME, command completion, source synchronization, and undo/redo.
- [x] 8.9 Separate settings persistence/validation from managed-background I/O; verify atomic saves, sanitization, background import/clear/fallback, and appearance state.
- [x] 8.10 Keep session guards and asynchronous generation checks intact while narrowing UI/runtime interfaces; verify stale-result rejection, dirty/close/save guards, queue transitions, and independent UI-kit modules.
- [x] 8.11 Split affected large desktop test files by subsystem without losing cases and update desktop architecture/testing docs; verify the same focused regressions are collected under the new modules.
- [x] 8.12 Run the milestone gates and desktop batch/session/layout/input regressions; verify representative editor, worker, and renderer behavior against stage 1.

## 9. Shared configuration and editor cleanup

- [x] 9.1 Consolidate stable application-directory resolution in a named engine configuration module; verify Linux/Windows path expectations and that existing settings/token/log/report locations remain unchanged.
- [x] 9.2 Provide shared preference projections for target and error-report directory while desktop retains its full schema; verify bridge/CLI read only their intended fields.
- [x] 9.3 Consolidate shared path sanitization and invocation-local CLI override handling; verify absolute/relative/blank/null-byte behavior and existing precedence.
- [x] 9.4 Migrate desktop, bridge, and diagnostics callers without rewriting persisted data; verify legacy/corrupt settings, managed backgrounds, and startup fallback regressions.
- [x] 9.5 Preserve Office-session target/font isolation and target synchronization; verify session activity does not overwrite standalone defaults and authenticated target behavior remains correct.
- [x] 9.6 Audit editor public APIs and remove unnecessary visibility while retaining its framework independence; verify navigation, editing, deletion, templates, and undo/redo.
- [x] 9.7 Split the editor's large test suite by behavior and update configuration/editor documentation; verify all existing editor cases are still collected and shared configuration examples are accurate.
- [x] 9.8 Run the milestone gates and settings/diagnostic/target/editor regressions; verify no application-adapter dependency has entered engine or editor.

## 10. Modularize add-in sources and constrained builder helpers

- [x] 10.1 Establish an ordered ordinary-script loader for WPS Writer and a thin `main.js` entry point; verify the real entry page retains all Ribbon callbacks without new runtime tooling.
- [x] 10.2 Extract Writer bridge/auth, session, host insertion/extraction, and toggle/batch modules; verify insertion, caret formatting, metadata, cold start, and communication-budget regressions.
- [x] 10.3 Establish the equivalent self-contained ordered modules for WPS Slides; verify picture insertion/editing, metadata, clipboard preservation, OMML restrictions, and host-specific budgets.
- [x] 10.4 Update WPS test harnesses to load the actual entry-page script order, including affected auxiliary pages; verify missing or reordered dependencies are detected by behavior tests.
- [x] 10.5 Expand syntax checks to every shipped add-in script and update static-serving/package tests for subdirectories; verify traversal protection and complete installed resource trees.
- [x] 10.6 Preserve per-host action caching, chunk sizes, byte budgets, concurrency, and serial replacement/yielding; verify bounded-request tests for Writer and Slides.
- [x] 10.7 Extract genuinely identical Python builder helpers without changing VBA source/module topology; verify host-specific references, document modules, and CFB streams remain correct.
- [x] 10.8 Rebuild both Word and PowerPoint artifacts after shared builder changes; verify full VBA/Ribbon/source checks and unchanged public macro/project/module identities.
- [x] 10.9 Verify source-copy installation and packaging include all WPS scripts, both VBA artifacts, and required assets; verify isolated installer/package-content tests for all four hosts.
- [x] 10.10 Update add-in source/build/testing documentation, Python requirements only if needed, and affected CI commands; verify documented rebuild and test commands run as written.
- [x] 10.11 Run Python discovery, WPS syntax/regression tests, generated-asset checks, affected native tests, and milestone gates; verify host-specific output behavior and packaged artifacts agree.

## 11. Final integration and acceptance evidence

- [x] 11.1 Run the four repository Rust gates on the final tree with zero warnings and record their outcomes; verify all five packages are included where required.
- [x] 11.2 Run the architecture checker, full dependency audit, Python discovery, WPS tests, generated-asset checks, and workflow/install-script validation; verify every applicable automated check passes.
- [x] 11.3 Repeat representative normalized conversions, visual inspection, timing, and worker-memory checks; verify any difference from stage 1 is explained before claiming behavior preservation.
- [x] 11.4 Build/stage Windows x64 and Linux x64 products where available and inspect stable/prerelease outputs without publishing; verify both binaries, four add-ins, versions, resources, package names, and metadata.
- [x] 11.5 Exercise available disposable-profile/VM install, upgrade, uninstall, URI, bridge startup, and resource discovery scenarios; verify managed registrations are correct and unrelated add-ins remain intact, recording unavailable platforms explicitly.
- [x] 11.6 Exercise available Word, PowerPoint, WPS Writer, and WPS Slides insert/edit/save/toggle and desktop batch flows; verify host artifact restrictions and record unavailable hosts without treating mocks as runtime proof.
- [x] 11.7 Reconcile README, architecture/testing docs, agent instructions, repo skills, and scripts with the final tree; verify no active build/test/release instruction relies on obsolete source paths or Rust adapter namespaces.
- [x] 11.8 Review the final diff and acceptance evidence against proposal, design, and both deltas; verify there are no unresolved required checks, unintended feature changes, version bumps, tags, publishes, or real-profile modifications.

## Workflow follow-up

- Review implementation results and platform/host limitations before archiving the change.
- Archive through the OpenSpec archive workflow so the two capability deltas are reconciled with main specs; verify the archived result afterward.
- Handle a future VBA multi-module migration or additional library split as a separately scoped change.
