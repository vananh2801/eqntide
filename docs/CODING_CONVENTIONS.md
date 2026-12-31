# Coding Conventions & Repository Structure (EqnTide)

This document defines the architectural boundaries, module layout, declaration ordering, naming rules, documentation standards, and verification gates across the five-crate workspace (`eqntide`, `eqntide-editor`, `eqntide-bridge`, `eqntide-cli`, `eqntide-desktop`).

---

## 1. Core Principles

1. **Memory Safety**: Preserve `#![forbid(unsafe_code)]` at the root of all five crates ([`crates/eqntide/src/lib.rs`](../crates/eqntide/src/lib.rs), [`crates/eqntide-editor/src/lib.rs`](../crates/eqntide-editor/src/lib.rs), [`apps/desktop/src/main.rs`](../apps/desktop/src/main.rs), [`apps/cli/src/main.rs`](../apps/cli/src/main.rs), and [`crates/eqntide-bridge/src/lib.rs`](../crates/eqntide-bridge/src/lib.rs)). Never introduce `unsafe` blocks.
2. **Minimal Visibility**: Keep crate-root `pub` APIs intentionally narrow. Share internal helpers and fields only via `pub(super)` or `pub(crate)`.
3. **Single Responsibility per File**: Prevent multi-thousand-line monoliths from returning. When a file grows past ~600–800 lines or accumulates unrelated responsibilities, split it into cohesive submodules.
4. **Standard Rust Module Layout**: Use standard `mod.rs` / directory modules. **Never** use `#[path = "..."]` attributes to stitch unrelated files together.
5. **Separate Large Test Suites**: Small test suites stay in a trailing `#[cfg(test)] mod tests` block; large suites (~200+ lines) belong in a dedicated `tests.rs` file or `tests/` submodule directory.

---

## 2. Workspace Architecture & Module Layout

Conversion service errors use semantic `ServiceErrorKind` categories rather
than HTTP status codes. The bridge owns HTTP translation and wire-level batch
summary construction. Direct desktop callers inspect the semantic cancellation
category; transport adapters preserve their existing public response behavior.

Engine-owned contracts live in `crates/eqntide/src/service/contracts.rs`. Equation formats,
document targets, and Flat OPC selections retain unknown hints explicitly so
validation and autodetection keep their existing order. HTTP DTOs and conversion
adapters belong to `crates/eqntide-bridge/`; direct desktop document conversion uses engine
contracts and a desktop-owned serializable worker response. Engine diagnostic
payloads expose only labeled text or named bytes, not DOCX extraction internals.

Snippet conversion returns encoded artifacts and metrics. The bridge publishes
completed files atomically and owns their session/snippet lifetime; the engine
does not create add-in preview paths. Input contracts borrow large payloads when
possible, and artifact buffers move into the bridge without copying. Session
artifact replacement and snippet publication both stage sibling temporary files.

The workspace has five packages with one-way application/library dependencies:

```text
apps/cli/src/                       # CLI entry point and cli/{conversion,dispatch,paths,tests}
crates/eqntide-editor/src/          # UI-independent editor, navigation, deletion, structures
crates/eqntide-bridge/src/          # HTTP/session application adapter
|-- lib.rs                         # Public bridge API and protocol re-exports
|-- compute.rs                     # Wire/domain translation and bounded batch orchestration
|-- compute/tests/                 # Adapter and host-output regressions
|-- artifacts.rs                   # Atomic publication and caller-owned artifact lifetime
|-- protocol.rs                    # HTTP JSON contracts
|-- server/                        # Auth, HTTP, routes, resource containment, launcher
|-- session/                       # Session state, synchronization, diagnostics, cleanup
|-- text.rs                        # Shared text/line-break normalization helpers
+-- uri.rs                         # Desktop launch URI parsing
crates/eqntide/src/                  # eqntide engine library
|-- latex/                         # Parsing, extensions, validation metadata, scan contracts and UTF-16 spans
|-- service/                       # Contracts and document/snippet/batch orchestration
|-- config/                        # Stable paths and read-only preference projections
|-- diagnostics/                   # Privacy-safe report bundles, correlation, and retention
|-- docx/                          # Packages (`package/`), PPTX OMML (`pptx_omml.rs`), discovery, options, pipelines, Flat OPC
|-- omml/                          # Structural decode (`decode/`) and encode (`encode/`)
|-- ole/                           # CFB reader, writer, and metafile helpers
|-- mtef/                          # Binary decode, encode, and template families
|-- render/                        # Math layout, fonts, and encoded previews
|-- tikz/                          # Local TeX TikZ compilation, templates, PNG `iTXt` metadata, UTF-16 spans
|-- catalog/{lookup,templates,tikz}.rs # Static inventory, tree construction, and TikZ math completion
|-- mathml_to_latex/                # Tokens, structures, scripts, tables, styles, symbols
|-- xml/                            # DOM, parsing and serialization
|-- mathml/                        # AST definitions and lightweight structural classifiers
+-- {notation,symbols,error,version}.rs

apps/desktop/src/                   # Native desktop application
|-- main.rs                        # Minimal binary entry point
|-- bootstrap.rs                   # Arguments, panic reporting, instance and window startup
|-- events.rs                      # Crate-local payloads and repaint-aware sender
|-- renderer.rs                    # Renderer selection and software-adapter classification
|-- status.rs                      # Structured localized status/error messages
|-- window.rs                      # Shared desktop/dialog viewport, icon, and hidden-window helpers
|-- app/                           # Shared App state and subsystem methods
|   |-- {state,events,background,gpu,navigation,placeholders}.rs
|   |-- shell/                     # Declarative tab specs (tabs.rs), sidebar, footer, status bar and sizing
|   |-- zone_nav/                  # Per-tab zone specs, Alt overlay, Ctrl+Tab and zone-scoped Tab routing
|   |-- dialogs/                   # Matrix, shortcut conflict and finish decisions
|   |-- {batch,palette,about,tikz}/ # Feature views and actions
|   |-- preferences/               # Settings views, persistence and shortcut handling
|   |-- canvas/                    # Painting, rendering, geometry, hit testing, navigation, focus
|   |-- completion/                # Shared completion state, key interception and virtual popup
|   |-- keyboard/                  # Canvas keys/text and command popup adapter
|   |-- {pins,session}/            # Pinned formulas and editor session lifecycle
|   +-- tests/                     # Focused UI and session regressions
|-- dialog/                        # Standalone localized add-in notification dialog runner
|-- file_drop/                     # Native file drag-and-drop handling (including Wayland payloads)
|-- i18n/                          # Desktop locale bundles (`en`, `vi`, `ru`) and lookup helpers
|-- perf/                          # Idle diagnostics, software damage tracking, guarded tooltips, frame pacing
|-- ui/                            # Reusable controls, focus rings, cards, wallpaper crop, layouts, tooltips, icons, scrolling, popups and modals
|-- update/                        # GitHub release checking, SHA-256 download verification, and platform install handoff
|-- batch/                         # Queue model, tree/output, conversion and worker stages
|-- settings/                      # Persisted schema/validation and managed-background I/O
+-- {commands,instance,palette,runtime,shortcuts,software_painter,theme,version,wgpu_runner}.rs
```

The engine does not depend on any other workspace package. Editor and bridge
depend on the engine; CLI depends on engine and bridge; desktop depends on all
three libraries. Engine and editor builds contain no CLI parser or HTTP-server
dependencies. Wire-level tests live in the bridge rather than importing it from
engine tests.

OMML decoding separates structural traversal (`crates/eqntide/src/omml/decode/mod.rs`), structures, accents, tables, and text-run handling (`decode/runs.rs`) into focused submodules. The text-classification helpers remain publicly re-exported through `decode` and `omml/mod.rs`. Focused regression suites live under the corresponding `tests.rs` and `tests/` modules; see [TESTING.md](TESTING.md) for their locations and test commands.

### Desktop UI boundaries

- Keep reusable egui components in `ui/`. Pass localized labels, theme tokens, geometry and selection state. Return a response or changed selection so the caller can apply feature actions. Both `app/` and standalone `dialog/` can use these controls.
- Keep display tokens and icon styles in `theme`. Keep preference serialization and validation in `settings/`. The preferences view delegates writes, window updates and cache invalidation to its own feature.
- Use `ui::modal` for shared frames, action rows and keyboard routing. Each feature chooses its focus order, Escape policy and return target. Popup callers supply stable IDs, anchors and pivots and handle dismissal.
- Register new desktop tabs declaratively in `app/shell/tabs.rs` (`AppTab::chrome()`, `SECONDARY_TABS`, `draw_active_tab_*`) and `app/zone_nav/spec.rs` (`ZoneKind`, `ZoneSpec`, `zones_for_tab()`). Inside tab views, use `draw_tab_back_header`, `register_zone_rect`, `register_zone_response`, `register_zone_numeric`, and `ui::focus` so `Alt` zone overlays, `Ctrl+Tab`, zone-scoped `Tab`/`Shift+Tab`, two-mode numeric controls, and focus rings work automatically without adding per-tab branches in `zone_nav` or `shell`.
- Qualify `crate::batch` and `crate::palette` where their names overlap with feature modules. The crate-level modules own conversion and palette data. The corresponding `app/` directories own presentation and user actions.

### Preserving `apps/desktop/src/app/` Structure

- Keep shared window state in `struct App` inside `apps/desktop/src/app/mod.rs` using cohesive subsystem state structs defined in `apps/desktop/src/app/state.rs` (with `Settings` as the single source of truth for persisted preferences, typed `AppTab`/`DocumentTarget`, and structured `StatusMessage`).
- Place each subsystem's `impl App` methods in its matching submodule under `apps/desktop/src/app/`.

---

## 3. Top-Down File Declaration Order

Every non-test `.rs` file **must** follow this 7-layer top-down order so readers see high-level contracts before low-level details:

1. **`//!` Module Doc**: Purpose of the module (plus an ASCII workflow diagram on major orchestration/pipeline modules).
2. **`#![...]` & `mod` / `use`**: Crate attributes (root only), submodule declarations, and `use` imports.
3. **`const` & `type`**: Constants and type aliases (`pub` → `pub(crate)`/`pub(super)` → private).
4. **Public APIs (`pub` / `pub(crate)` / `pub(super)`)**:
   - Exported `struct`, `enum`, and `trait` definitions with their `impl` blocks.
   - Inside each `impl`, order methods as: constructors (`new`, `from_*`) → queries/predicates (`is_*`, `has_*`, `can_*`) → mutations/actions/UI draw.
   - Module-level public functions.
5. **Private Types & Impls**: Internal `struct` / `enum` definitions (e.g., `DirNode`, `WorkerRequest`, `Scanner`) and their `impl` blocks.
6. **Private Helpers**: High-level orchestrator helpers first, leaf utility functions below.
7. **Tests**: `#[cfg(test)] mod tests { ... }` or `#[cfg(test)] mod tests;` always at the very end of the file.

---

## 4. Naming Rules

### 4.1. Files, Modules, Types, and Constants

| Item | Convention | Rule | Good Examples | Avoid |
| --- | --- | --- | --- | --- |
| File / Module | `snake_case` | Reflects a single domain/responsibility | `session_routes.rs`, `latex_extensions.rs` | `utils2.rs`, `misc_stuff.rs` |
| `struct` / `enum` / `trait` | `UpperCamelCase` | Clear noun or noun phrase | `BatchRowOutput`, `ThemeTokens`, `GpuProfile` | `Data`, `Manager`, `Ctx2` |
| `const` / `static` | `SCREAMING_SNAKE_CASE` | Include units or bounds where helpful | `MAX_BACKGROUND_EDGE`, `FONT_PT_RANGE` | `MAX`, `LIMIT_1` |

### 4.2. Functions and Methods

All functions and methods use `snake_case` and follow consistent semantic prefixes:

1. **Boolean Predicates (`is_*`, `has_*`, `can_*`, `should_*`)**:
   - Always prefix boolean queries instead of bare nouns/adjectives.
   - Workspace examples:
     - [`Node::is_token`](../crates/eqntide-editor/src/node.rs), [`Node::is_row`](../crates/eqntide-editor/src/node.rs), [`Node::is_opaque`](../crates/eqntide-editor/src/node.rs) *(never `token()`, `row()`, `opaque()`)*
     - `is_dirty()`, `can_save()`, `has_selection()`, `should_blink()`, `is_software_adapter_name()`
2. **Type Conversions (`as_*`, `to_*`, `into_*`, `from_*`)**:
   - `as_*`: Cheap reference/view cast (`O(1)`, no allocation), e.g., `as_str`.
   - `to_*`: Allocates or reconstructs a new value without consuming `self`, e.g., [`Node::to_math_node`](../crates/eqntide-editor/src/node.rs), `to_xml`, `to_latex`, `to_egui`.
   - `into_*` / `from_*`: Consumes `self` or constructs from an input, e.g., `from_parts`, `from_conversion`, `into_raw`.
3. **UI, Rendering, and Event Handlers (`desktop` and `render`) — Verb-First**:
   - `draw_*`: Render `egui` UI chrome/panels/widgets (`draw_ui`, `draw_shell`, `draw_sidebar`, `draw_footer`, `draw_status_bar`, `draw_editor`, `draw_canvas`, `draw_batch_tab`, `draw_settings_tab`, `draw_dialogs`).
   - `handle_*`: Process user input, IPC/bridge requests, or lifecycle actions (`handle_canvas_keyboard`, `handle_window_request`).
   - `process_*`: Drain and dispatch queued events or work items (`process_events`, `process_items_sequential`).
   - `sync_*`: Synchronize state between models/renders (`sync_render`, `sync_latex_from_editor`).
   - `hit_test_*`: Resolve pointer coordinates against canvas geometry (`hit_test_caret`, `hit_test_placeholder`).
   - `render_*` / `rasterize_*`: Generate previews, EMF/SVG/PNG output, or CPU bitmaps (`render_preview`, `render_emf`, `rasterize_cover_background`).
   - `sanitize_*` / `resolve_*`: Validate inputs and resolve safe filesystem paths (`sanitize_background_filename`, `resolve_managed_background_path`).

### 4.3. Local Variables and Closure Parameters

- **No single-letter local variables or closure parameters** (`a`, `b`, `c`, `d`, `e`, `f`, `n`, `p`, `r`, `s`, `t`, `w`, `z`, etc.). Use descriptive domain names:
  - `app` instead of `a`
  - `layout_box` instead of `b`
  - `font_set` instead of `f`
  - `err` instead of `e`
  - `entry` / `row` / `item` / `node` instead of `x` / `r` / `it`
  - `path` / `parent_path` instead of `p`
  - `name` / `text` / `source` instead of `n` / `s`
  - `bytes_read` instead of `n`
  - `|first, second|` instead of `|a, b|` in comparators
  - `|arg|`, `|val|`, `|duration|`, `|depth|`, `|flag|` instead of `|a|`, `|v|`, `|d|`, `|s|`
- **Permitted 1-letter exceptions**:
  1. Loop indices: `i`, `j`, `k` (prefer `idx` / `row_idx` when referenced across larger blocks).
  2. 2D coordinates: `x`, `y`.
  3. RGBA color channels: `r`, `g`, `b`, `a` (prefer `alpha` or `alpha_norm` when standalone in blending math).
  4. Texture UV coordinates: `u`, `v`.
- **Avoid helper shadowing in tests**: In `apps/desktop/src/app/tests/*.rs`, initialize test fixtures explicitly via `let mut app = crate::app::tests::helpers::app();` so the local `app` does not shadow the helper function inside the same scope.

---

## 5. Documentation & Comments (`//!`, `///`, `//`)

1. **English Only**: All `//!` module headers, `///` docstrings, and `//` inline comments must be written in concise, clear **English** *(preserve intentional Unicode math symbols, Greek characters, or multilingual strings only when they represent domain/test data)*.
2. **Module Headers (`//!`)**:
   - Every non-test `.rs` file starts with a `//!` summary explaining its role.
   - Major orchestration and pipeline modules (`crates/eqntide/src/lib.rs`, `crates/eqntide-editor/src/lib.rs`, `crates/eqntide/src/service/mod.rs`, `crates/eqntide/src/diagnostics/mod.rs`, `crates/eqntide-bridge/src/server/mod.rs`, `crates/eqntide/src/docx/flat_opc/mod.rs`, `crates/eqntide/src/mtef/decode/mod.rs`, `crates/eqntide/src/omml/encode/mod.rs`, `crates/eqntide/src/render/mod.rs`, `crates/eqntide/src/docx/pipeline.rs`, `apps/desktop/src/app/mod.rs`) include an ASCII data-flow diagram (`+`, `-`, `|`, `-->` or `──▶`).
3. **API & Field Docs (`///`)**:
   - Document all `pub`, `pub(crate)`, and `pub(super)` structs, enums, variants, constants, key fields, and core functions.
4. **Clean Intra-Doc Links**:
   - Do **not** link from a `pub` item's `///` comment to a private or `pub(super)` item using `[...]` (triggers `rustdoc::private-intra-doc-links`). Use plain code backticks (`` `helper_name` ``) for private items.
   - Disambiguate names shared by a function and a module (e.g., `` [`mathml_to_latex`](crate::mathml_to_latex()) `` or `mod@crate::mathml_to_latex`).

---

## 6. Safety Invariants & Engineering Practices

- **Atomic File Writes**: When writing `.docx` outputs, `settings.json`, managed background images, or error report bundles (`<bundle>.md` and `payloads/*`), stage into a `tempfile` inside the **same parent directory**, flush/`sync_all()` where required, and commit via `persist` or `persist_noclobber`. Never mutate destination or source files partially on failure or cancellation.
- **Cooperative Cancellation**: Background batch and conversion jobs accept `Option<&AtomicBool>` / `&Arc<AtomicBool>` (`*_with_cancel`) and check the flag before and between expensive steps.
- **UI Thread Communication**: Background threads in `apps/desktop/` report back solely via [`EventSender<Event>`](../apps/desktop/src/events.rs), which requests an `egui` repaint without sharing mutable UI locks.
- **Isolated Tests**: Filesystem tests must use `tempfile::tempdir()` and leave zero artifacts outside temporary directories.

---

## 7. Mandatory Verification Gate

Before committing or finishing any code change, all four workspace checks must pass with zero warnings:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

The `test-support` engine feature exposes hidden synthetic DOCX fixture builders
for application/library development tests. It is enabled by dev-dependencies and
is absent from default product builds; a separate test-helper crate is unnecessary.

### Engine responsibility boundaries

`latex/` owns parsing, validation metadata (`latex/validation.rs`), and bounded scanning, including its text analysis contracts. `symbols/` owns canonical operator, arrow, function, embellishment, command-alias, and styled-letter inventories; `mathml/` exposes lightweight structural classifiers shared between layout and `eqntide-editor`. Parsing reads `catalog::lookup` data; catalog template construction calls parsing. Engine code and application callers use `eqntide::latex`, without service parsing facades. Semantic errors are shared through `error/`; service request/result types remain in `service/contracts.rs`.

`service/` separates representation decoding, document conversion, snippet encoding, and ordered batch extraction. DOCX-to-OMML separates relationships, preparation, rewriting, diagnostics, and cleanup. Flat OPC separates package builders, base64, single-equation decoding, and streaming batch stages. MTEF templates dispatch to basic, fence, decoration, operator, and arrow families. Font initialization, metrics, drawing, and geometry stay behind one immutable font set; arrow assembly stays private to layout. XML keeps its DOM separate from parser and serializer state.

### Desktop queue and asynchronous state

Each `BatchEntry` owns its source item, shared selection state, last output metadata, and structured outcome. The UI never resizes parallel row arrays. Duplicate source paths can acquire folder context without losing their shared selection. `App::batch_run` groups counters, captured target/overwrite/timestamp, stop token, and report path; persisted batch defaults remain in `Settings`. Worker request/event serialization stays in `batch/protocol.rs`, with separate subprocess client and stdio loop.

Render, LaTeX, background-import, and update generations still guard asynchronous results. Session dirty/save/close checks remain in the session/UI layer; UI-kit modules accept UI tokens and inputs without depending on `App`. Canvas and keyboard child modules share methods only within the application.

### Configuration and editor ownership

`eqntide::config` is the only production owner of the platform application identity. It resolves configuration/local-data roots, settings and default report paths. Small read-only projections load target and report-directory fields independently of the desktop schema. Report overrides resolve per invocation with the existing override -> settings -> platform-default order; projections do not write or migrate JSON. Desktop retains appearance, background, shortcuts, complete persistence, and sanitization. Bridge session target/font values remain isolated from standalone preferences.

The editor exposes immutable state views, edit/navigation/structure operations, and an observable `revision()`; revision mutation stays inside editor transactions and undo/redo. Node values and opaque-tag classification remain public for import validation and canvas structure inspection. Editing, deletion, navigation, and structure regressions have separate modules under `crates/eqntide-editor/src/tests/`.

### Add-in source ownership

WPS hosts use ordinary scripts loaded explicitly by their own entry page. State/budgets, authenticated bridge access, session handling, Ribbon logic, host extraction/insertion, and toggle batching are separate files; runtime registration checks load order. Keep all public Ribbon callbacks global through thin `main.js` wrappers. Auxiliary pages load only their own scripts. Communication chunk sizes, concurrency, caching, and serial host mutation/yielding remain host-specific.

Shared Python builder helpers encode common CFB directory entries and project metadata. Word's document module and each host's VBA stream tree/references remain owned by the corresponding builder. VBA `.bas` topology is unchanged.
