# Design

## Context

See [proposal.md](proposal.md) for motivation and scope. The current workspace has a root `eqntide` library/binary package, `crates/eqntide-editor`, and `desktop`. The root library exports `cli` and `bridge`; its unconditional dependencies include `clap` and `tiny_http`. A dependency-tree inspection confirms that both reach editor builds through `eqntide`.

Conversion services import bridge DTOs and return HTTP-style errors. Some snippet conversions also create host-facing temporary files. Desktop batch conversion calls those services in process, but exposes bridge-owned document request/response types. Desktop additionally launches its own headless worker subprocess to reclaim memory after a batch.

Source-layout assumptions occur in embedded fonts/icons/OLE assets, Windows resources, bridge add-in discovery, fixture loaders, manifest-inspecting tests, packaging version readers, and documentation. WPS test harnesses currently load monolithic `main.js` files. VBA builders construct specific project/module stream layouts.

Confirmed decisions:

- There are no external Rust API consumers. Rust namespaces, signatures, data types, and visibility can change without compatibility facades or deprecated wrappers.
- The current VBA project/module topology remains intact in this change. Splitting VBA into multiple compiled modules is a separate future change.
- Product behavior remains the regression baseline: CLI and HTTP contracts, equation output, settings/data locations, security and communication bounds, and distribution contents.
- Official package targets remain Windows x64 and Linux x64. Existing dependency-audit target coverage is retained independently of package support.

## Goals / Non-Goals

**Goals:**

- Make application adapters depend on reusable libraries in one direction.
- Give each conversion contract, artifact, preference, resource, and test an explicit owner.
- Finish with five workspace packages, shared version inheritance, and independently checkable headless libraries.
- Stage changes so each completed milestone builds and can be reviewed or reverted as a coherent unit.
- Make dependency and release validation enforce the delta specifications automatically.

**Non-Goals:**

- New conversion features, parser/layout algorithm changes, UI redesign, or format support changes.
- A Rust API compatibility facade, a new bridge executable, or replacement of the desktop batch subprocess model.
- Separate crates for every codec, renderer, AST, settings component, or test helper.
- A JavaScript framework/bundler migration, a VBA multi-module migration, or a new installation layout.
- A version bump, release tag, publish, installation into real user profiles, or a settings-schema migration as part of implementation by default.

## Decisions

### 1. Use five packages with a workspace-only root

```text
eqntide/
|-- Cargo.toml                         # workspace-only manifest
|-- Cargo.lock
|-- apps/
|   |-- cli/                          # eqntide-cli
|   +-- desktop/                      # eqntide-desktop
|-- crates/
|   |-- eqntide/                      # conversion engine and services
|   |-- eqntide-editor/               # structural editor
|   +-- eqntide-bridge/               # HTTP/session adapter
|-- addins/{word,powerpoint,wps-docs,wps-slides,shared}/
|-- assets/{brand,fonts,icons,ole}/
|-- scripts/{assets,checks,install,packaging}/
|-- tests/{fixtures,python,wps}/
|-- docs/
+-- openspec/
```

`default-members = ["apps/cli"]` preserves a lightweight default build. Product builds, documentation, linting, tests, and packaging use explicit packages or `--workspace`.

Permitted workspace normal/build edges are:

| Package | Permitted workspace dependencies |
| --- | --- |
| `eqntide` | None |
| `eqntide-editor` | `eqntide` |
| `eqntide-bridge` | `eqntide` |
| `eqntide-cli` | `eqntide`, `eqntide-bridge` |
| `eqntide-desktop` | `eqntide`, `eqntide-editor`, `eqntide-bridge` |

Keep the engine package name `eqntide` because it remains the primary conversion library, not to preserve legacy APIs. All obsolete CLI/bridge exports and repository callers migrate directly. Crate roots retain their safety attributes; new CLI and bridge roots receive the same safety boundary.

Alternatives: retaining the root library/binary package leaves CLI ownership ambiguous; feature-gating adapters adds combinations without resolving ownership; a compatibility facade creates unnecessary extra packages. Further model/renderer crates can be reconsidered only with a concrete consumer or measured build benefit.

### 2. Make conversion services transport-independent

Organize engine services around contracts, input decoding, documents, snippets, batch conversion, and typed errors. Bridge DTOs remain in `eqntide-bridge::protocol`; serde defaults, wire strings, aliases, status fields, and optional correlation metadata are interpreted at that boundary.

Engine contracts express supported input/output formats, preview selection, document target/options, rendering metrics, cancellation, and diagnostic results. They do not contain HTTP status codes, session identifiers, desktop state, or add-in temporary file paths. Correlation belongs to the caller's diagnostic context.

Use explicit error classes for invalid arguments, missing inputs, unsupported equations, cancellation, and execution failures. Bridge adapters preserve the existing per-operation HTTP mapping and per-item skip/error counts; CLI adapters preserve exit-code and output-stream behavior. Do not flatten all I/O errors into missing-input errors.

Capture every existing accepted alias, detection order, fallback, and optional field before replacing string dispatch. Preserve context-specific font validation: current CLI, service, and UI ranges are not interchangeable. The document contract must represent CLI capabilities such as math-font selection and fallback embedding instead of reducing them to the current smaller bridge DTO.

Route modules invoke services and translate results. Expose narrow diagnostic/result contracts where the bridge currently reaches `pub(crate)` engine types; do not make all DOCX internals public to complete extraction.

Alternative: moving the existing DTO file unchanged into the engine is simpler initially but would retain transport-shaped contracts and HTTP error semantics in direct callers.

### 3. Give the bridge ownership of host-facing artifact lifetimes

```text
HTTP wire request --> bridge validation/adapter --> engine operation
                                                    |
                                                    v
                                            output bytes + metrics
                                                    |
                                                    v
HTTP wire response <-- artifact paths <-- bridge artifact storage
                                           |
                                           +--> session cleanup / snippet expiry
```

The engine generates encoded content and metadata; the bridge publishes the requested host artifacts and records their ownership. Use move semantics for large buffers and avoid producing formats the requesting host does not require.

Retain the existing artifact matrix:

| Operation | Required behavior |
| --- | --- |
| Document OMML session | Flat OPC/OMML result without requiring temporary preview or PPTX files |
| Document MathType session | Legacy EMF behavior without requiring PNG generation |
| Presentation MathType session | EMF and PNG paths with equation metadata |
| Picture snippet | Requested picture artifacts and dimensions |
| PPTX OMML snippet | PPTX artifact and existing accompanying fields |
| Flat OPC MathType snippet | Existing package/metrics behavior without introducing unnecessary temp files |

Record the exact current behavior of the `mathtype` alias before adapting it, including best-effort artifact behavior. Do not silently strengthen an optional artifact into a mandatory failure condition.

Stage writes with sibling temporary files, publish only completed files, and roll back newly created files if a multi-artifact operation fails. Returned paths must remain valid until session removal/cancellation/expiry or snippet retention cleanup, not merely until a Rust return value is dropped. Validate session existence before any artifact creation. Keep existing recognized filename prefixes and stale-file cleanup scope.

Alternative: keeping filesystem publication in the engine would prevent engine operations from being cleanly reused in direct callers and leave cleanup ownership split across packages.

### 4. Separate LaTeX parsing, catalog data, and service orchestration

Move reusable LaTeX parsing and scanning behind an engine `latex/` module. Split extensions by coherent responsibilities such as script rewriting, marker handling, environments, and normalization. Give scanning its own transport-neutral options and results while retaining UTF-16 offsets.

Separate catalog lookup data from template construction. Parsing may read symbol/command lookup data; template construction may call parsing. Parsing must not depend on template builders or conversion-service orchestration. Rendering and editor operations continue to share the same symbol semantics.

Split oversized MathML-to-LaTeX serialization and codec/layout modules by structure family while keeping algorithmic behavior unchanged. Re-exports are chosen for a useful new API, not legacy source compatibility. Avoid a generic `utils` module or renaming unrelated modules during extraction.

Alternative: mechanically moving the existing service directory preserves its mixed parser/application responsibilities and misses the dependency problem inside the crate.

### 5. Group desktop responsibilities without replacing its event model

Keep `App` as the owner of application state and maintain subsystem grouping and matching `impl App` modules. Move event contracts and background payload types out of `main.rs`; bootstrap handles flags, renderer selection, and startup. Background work continues through `EventSender<Event>`, including repaint notification and generation IDs that discard stale results.

Split batch code into queue/model, selection/tree, output policy, conversion orchestration, worker protocol, subprocess client, and worker loop. Preserve `eqntide-desktop --batch-worker`, line-delimited JSON, cooperative stop, sequential files, per-document parallelism, and worker exit for memory reclamation. Keep filesystem policy explicit so CLI directory naming and desktop timestamped output do not become accidentally identical.

After extracting modules, consolidate parallel queue vectors into a row/entry owning its item, independent selection flags, log/outcome, and output metadata. Perform this as a separately tested representation change. Group the remaining batch run state without simultaneously redesigning all `App` fields.

Separate canvas painting, hit testing, caret/navigation, and selection geometry. Separate settings serialization/validation from managed-background I/O and image processing. UI-kit modules remain independent of `App`; runtime adapters own blocking bridge I/O and IPC.

Alternative: a wholesale MVC/event-framework rewrite would introduce a second architecture migration and obscure preservation of focus, IME, undo/redo, session guards, and renderer fallback.

### 6. Share application paths and preference projections in the engine

Use a small, named engine configuration module for stable application paths and shared preference projections. Desktop owns its complete settings schema and persistence; bridge and CLI read only the fields they use, such as target and error-report directory. Explicit CLI overrides remain invocation-local.

Keep directory identities, JSON keys, defaults, sanitization, target synchronization, managed backgrounds, token locations, and error-report retention/redaction unchanged. Consolidate repeated path and sanitizer behavior without turning desktop appearance state into a library contract. Session-supplied target/font values remain separate from persisted standalone defaults.

Alternative: a sixth platform/config crate adds overhead for a small shared concern; importing desktop settings into libraries reverses the package graph.

### 7. Centralize versions and dependencies and resolve actual membership

Set the base version once in `[workspace.package].version`; every member uses `version.workspace = true`. Inherit suitable metadata and shared dependency versions, while keeping package-specific features and target conditions explicit. Keep release profiles and Windows CRT configuration at workspace scope.

Packaging obtains complete membership and resolved package versions from read-only `cargo metadata --no-deps --format-version 1 --locked --offline`, then inspects raw member TOML to enforce inheritance rather than accepting a coincidentally matching explicit version. Share this resolver between packaging and release checks. Metadata lookup does not build binaries, update the lockfile, or publish anything; failures must name the invalid member or missing prerequisite. Tests can inject metadata fixtures to exercise failures without compiling.

Preserve release-label precedence, clean base versions, prerelease DEB/RPM ordering, binary version reporting, update asset selection, and build-tag rerun triggers. Do not hardcode the old three-manifest list or accidentally validate only default members.

Alternative: a handwritten Cargo membership resolver risks disagreeing with Cargo about globs, excludes, and implicit path members; metadata provides the authoritative package set. The added prerequisite is that source packaging has Cargo available for a read-only metadata query.

### 8. Keep source and installed resource discovery distinct

Keep shared source assets at repository root and update embedded asset paths deliberately for the new crate depths. Avoid copying fonts/OLE assets into every crate or generating duplicate sources merely to repair paths.

Installed bridge resources are found relative to the executable before any source fallback. Development fallback must point explicitly to the checkout root despite the bridge's new manifest directory, and work when launched from an unrelated working directory. Preserve path-containment checks, symlink handling, token-file exclusion, and all runtime route paths.

Update desktop icon resources, font registration, atlas metadata, test fixtures, and generated-asset checks together with each move. For Rust fixture loaders use manifest-relative helpers; for shared fixtures keep one authoritative root. Package staging continues to copy the existing resources into the established installed layout.

Alternative: relying on the caller's current directory can make tests pass at repository root while installed or developer launches fail elsewhere.

### 9. Modularize WPS scripts while preserving host entry points

Use ordinary scripts with explicit order in each host's `index.html`, retaining the currently supported JavaScript environment. Separate bridge/auth helpers, session handling, Ribbon callbacks, host insertion/extraction, and toggle/batch orchestration. Keep `main.js` as a thin host entry point and retain required global callbacks.

Make each WPS directory self-contained for source installation and package copying. Share code only where host semantics really match; preserve each host's item/byte/concurrency budgets, cold start, yielding, and metadata. Update auxiliary pages when they load affected code.

Test harnesses must execute the same ordered script list as the real entry page, not an independent hand-maintained loader that can drift. Syntax checks cover every shipped JavaScript file. Static-serving and package-content tests exercise the new subdirectories.

Keep Word/PowerPoint `.bas` inputs and compiled module identities intact. Extract genuinely common Python builder helpers, retaining host-specific document modules, references, CFB stream topology, and full artifact verification. Do not migrate VBA modules or introduce a bundler in this change.

Alternative: splitting VBA source and CFB module topology together would require a separate host-runtime validation effort that the user explicitly deferred.

### 10. Place tests with owners and enforce architecture in CI

Move Rust integration suites to the package owning their behavior. Conversion matrices and visual exports belong to the engine; CLI executable behavior belongs to the CLI package; HTTP/session suites belong to bridge; private desktop/editor tests remain alongside their code. Shared binary fixtures remain under root `tests/fixtures`; Python and WPS suites remain root-level cross-product checks. Do not introduce a helper crate solely for tests. Existing synthetic DOCX builders are exposed through an opt-in, hidden `test-support` engine feature enabled only by downstream dev-dependencies; default product builds do not enable that feature.

Add a small architecture checker under `scripts/checks/` using Cargo metadata. Check permitted workspace edges and engine/editor production dependency closures without host-platform filtering; traverse normal/build edges and target predicates, excluding dev-only edges. Reject `clap`, `tiny_http`, and explicit window/UI packages such as `eframe`, `egui`, `winit`, `wgpu`, `softbuffer`, and `hdrshot-egui-backend` in those closures. Report the complete offending path. Cover both valid graphs and indirect/target-specific violations with isolated metadata fixtures.

CI retains full Windows/Linux workspace and packaging checks and the existing dependency audit targets. Add a headless engine/editor check that requires no GUI system packages. Update native test runners to select Rust packages explicitly and keep their documented modes. Changed modules receive focused tests; do not add tests that merely restate reversible file moves.

Alternative: source-text import checks cannot catch transitive or target-specific dependency regressions; a resolved package-graph check can.

## Risks / Trade-offs

| Risk | Mitigation |
| --- | --- |
| Rust API extraction exposes too much engine internals | Design narrow result/diagnostic APIs and remove legacy wrappers; review each new public export |
| Typed contracts alter aliases, validation, statuses, or per-item counts | Inventory existing behavior first and keep differential adapter regressions |
| Artifact ownership deletes files before a host reads them | Track explicit session/snippet lifetime and test cancellation, partial failure, and expiry |
| Output-byte restructuring increases memory or eagerly renders extra formats | Move buffers, preserve the host artifact matrix, and compare representative worker workloads |
| New manifest paths break embedded or runtime resources | Migrate all asset consumers at the same milestone and test from unrelated working directories |
| Version inheritance breaks standalone Python packaging expectations | Use a shared read-only metadata resolver, clear prerequisites, and fake-metadata tests |
| Desktop state reorganization changes focus/selection/session behavior | Extract modules before state representation changes; use existing focused UI regressions |
| WPS load order or globals break Ribbon activation | Derive test loading from the actual page and retain callback entry points |
| Common VBA builder extraction changes binary project structure | Preserve host-specific topology and rebuild/inspect both artifacts when shared code changes |
| Very broad diffs obscure regressions | Separate responsibility changes from file moves and finish each milestone with checks |
| Mock and structural tests miss Office runtime failures | Record real-host smoke results and explicitly identify unavailable hosts |

## Migration Plan

### Milestone order

| Stage | Main output | Depends on | Exit condition |
| --- | --- | --- | --- |
| 1. Baseline | Contract inventory, current checks, representative output/performance evidence | None | Existing failures and preserved behavior are distinguishable |
| 2. Service contracts | Transport-neutral requests/results/errors in the current layout | 1 | Service code no longer imports bridge DTOs |
| 3. Artifact ownership | Bridge-owned publication and cleanup | 2 | Artifact matrix and lifetime regressions pass |
| 4. CLI extraction | `apps/cli` and migrated callers/tests | 2, 3 | CLI behavior preserved; engine has no `clap` |
| 5. Bridge extraction | `crates/eqntide-bridge` and migrated application adapters | 3, 4 | Engine has no HTTP-server dependency; standalone/desktop hosting work |
| 6. Workspace relocation | Engine and desktop moved; inherited metadata; tooling paths updated | 4, 5 | All packages, assets, version checks, and native builds work in the new layout |
| 7. Engine modularization | LaTeX/catalog/service/codec/layout modules split | 6 | Conversion and visual regressions pass |
| 8. Desktop modularization | Events/bootstrap/batch/canvas/settings split | 6, 7 | Worker, session, focus, editor, and renderer regressions pass |
| 9. Shared config/editor | Shared path/preference projections and cohesive editor suites | 7, 8 | Persisted settings and session isolation regressions pass |
| 10. Add-in modularization | WPS ordered scripts and constrained builder cleanup | 5, 6, 9 | Host test loaders, artifacts, and package inputs agree |
| 11. Final integration | Architecture enforcement, all test runners, docs, package/host evidence | All previous stages | Required checks pass and runtime limitations are reported |

Build scripts, tests, CI, package readers, and docs directly affected by a stage are updated in that stage; stage 11 is a final reconciliation, not a period during which broken tooling is tolerated. Keep all implementation tasks unchecked until actually completed.

### Regression contracts

Use existing specs as acceptance contracts, particularly `bridge-and-parser-security`, `bridge-addin-compute`, `addin-communication-bounds`, `desktop-batch-conversion`, `desktop-settings-persistence`, `error-report-export`, and the conversion/render/editor specifications. Only dependency enforcement and inherited-version packaging have deltas in this change.

Before changing adapters, capture representative CLI exit codes/stdout/stderr, HTTP aliases/defaults/statuses/JSON fields, worker messages, host artifact requirements, settings sanitization, and error-report grouping/redaction. Reuse existing suites and add only meaningful gaps. Compare DOCX ZIP entries, XML semantics, and equation payloads with volatile metadata accounted for rather than requiring whole archives to match byte-for-byte.

Run the four repository gates at completed code milestones: format, warning-free workspace Clippy, locked all-target tests, and warning-free workspace documentation. Run dependency policy, Python, JavaScript, workflow/install-script checks, and visual exports when their areas are affected. Compare representative conversion time and worker memory against stage 1; investigate material changes before claiming behavior preservation.

Final native verification builds both binaries and stages all four add-ins for Windows x64 and Linux x64. Check clean and prerelease labels, version reporting, URI dispatch, startup configuration, installed add-in resources, and package contents. Use disposable profiles/VMs for install/upgrade/uninstall checks. Run available Word, PowerPoint, WPS Writer, and WPS Slides insert/edit/save and batch smoke tests, retaining presentation OMML restrictions. Report unavailable platforms/hosts separately from automated passes.

### Rollback and delivery

Use one change with sequential commits or review units per milestone. Separate moves from behavioral adapter work when practical, but keep every completed unit buildable. Revert a coherent milestone and its matching tooling changes if regressions cannot be resolved; no user-data migration is needed because stored schema and paths are retained. Runtime commands, wire contracts, and installed layout remain stable across rollback.

Do not bump a version, tag, publish, or perform real-profile installation solely to complete this refactor. When implementation is complete, archive this change through the normal OpenSpec workflow; runtime evidence and any unavailable manual checks accompany the final report.
