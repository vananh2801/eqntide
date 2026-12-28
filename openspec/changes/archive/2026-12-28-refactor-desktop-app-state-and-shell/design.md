# Design

## Context

See `proposal.md` for motivation. After Wave 1 (`unify-math-symbol-metadata` and `unify-desktop-completion`) and Wave 2A (`align-service-cli-and-bridge`), `apps/desktop/` still carries its largest maintainability hotspots:
- `struct App` in `apps/desktop/src/app/mod.rs` has 115 fields (`107 pub(super)`), 19 of which mirror `App.persisted: Settings`, plus primitive `tab: usize` and `target: String`.
- `sync_render` triggers re-entrant `process_events(ctx)` mid-frame, and `app/session.rs::localize_status_message` reverse-matches English worker error strings against `TextKey` templates.
- Three window/event-loop runners (`wgpu_runner`, `dialog/runner.rs`, Glow) duplicate startup `wgpu` adapter probing, cover-crop math, IME deduplication, Windows hidden-window `about_to_wait` rendering, and icon embedding; `dialog/mod.rs` deserializes `settings.json` without `Settings::sanitized()`.
- `shortcuts.rs`, `theme.rs`, `batch/`, and `build.rs` contain localized duplication and a 232-line hand-rolled JSON parser despite `serde_json` being in `[workspace.dependencies]`.

## Goals / Non-Goals

**Goals:**
- Remove all 19 mirrored fields from `App` so `self.persisted: Settings` is the single source of truth; introduce typed `AppTab` and `DocumentTarget` (or `TargetMode`) enums; group remaining `App` fields into cohesive sub-state structs while preserving `CODING_CONVENTIONS.md`'s subsystem `impl App` layout.
- Eliminate mid-frame re-entrant `process_events(ctx)` inside `sync_render` by applying synchronous render results directly without draining unrelated background events mid-`draw_shell`.
- Replace `localize_status_message` English string reverse-matching with a structured `StatusMessage` (`TextKey` + arguments or literal) on desktop events/sessions.
- Deduplicate shared window/render helpers across `wgpu_runner`, `dialog/runner.rs`, and `bootstrap.rs`/`software_painter.rs` (single `wgpu` adapter probe, shared cover-crop geometry, shared IME dedup helper, shared hidden-window render helper, shared viewport/icon builder, and `Settings::sanitized()` + adaptive accent resolution in `dialog/mod.rs`).
- Clean up `shortcuts.rs`, `theme.rs`, `batch/`, and replace the hand-rolled JSON parser in `apps/desktop/build.rs` with `serde_json` (while aligning `build.rs` locale-code validation with `sync_addin_locales.py`).

**Non-Goals:**
- Changing visual UI layout, colors, shortcuts behavior, or `settings.json` persisted schema compatibility.
- Replacing the zero-dependency SHA-256 or TAR extractor inside `apps/desktop/src/update/` with external crates (keeps `cargo-deny` minimal).
- Modifying `crates/**` or `addins/**`.

## Decisions

### 1. Eliminating Settings mirroring & grouping `App` state
- Read and mutate persisted preferences directly on `self.persisted` (with concise `App` helper accessors where read ergonomics matter) rather than maintaining 19 duplicate fields (`language`, `zoom`, `font_pt`, `latex_font_pt`, `target`, `category`, `batch_*`, `background_*`, `startup_focus`, `icon_style`, `symbol_notation`, `caret_underline`).
- Replace `tab: usize` with `enum AppTab { Editor, Batch, Settings, About }` and `target: String` with a typed target enum (matching persisted string serialization `"omml"` / `"mathtype"`).
- Group tightly related fields on `App` into small internal sub-structs (`SessionState`, `CanvasRenderState`, `BackgroundState`, `NavigationState`, `UpdateState`) so `struct App` drops from 115 flat fields to a readable ~15–20 top-level subsystem fields while keeping `impl App` methods in their existing subsystem files.
- Replace the two inline 5-condition modal checks in `app/shell/mod.rs` with `self.has_blocking_modal()`.

### 2. Non-re-entrant `sync_render` and structured status localization
- Because `request_render` already renders synchronously on the UI thread, apply its rendered texture/layout directly to `App` state instead of pushing `Event::Render` and calling `self.process_events(ctx)` mid-`draw_shell`. Background events (`Event::Session`, `Event::Batch`, `Event::Update`, `Event::Ipc`, etc.) drain strictly once at the top of the frame.
- Introduce a small `LocalizedMessage` / `StatusText` enum carrying either `(TextKey, args)` or an already-formatted dynamic error detail, eliminating the 82-line reverse-translation heuristic in `app/session.rs::localize_status_message`.

### 3. Shared desktop runner, theme, shortcuts, batch, and `build.rs` cleanup
- Pass the probed `wgpu` decision/adapter info from `bootstrap.rs` (or probe once inside `wgpu_runner`) so `wgpu::Instance` + `request_adapter` runs at most once on startup.
- Share one cover-crop math helper between `app/background.rs` and `software_painter.rs`, one IME dedup state helper between `wgpu_runner.rs` and Glow `App`, one viewport/icon helper between `bootstrap.rs` and `dialog/runner.rs`, and call `Settings::sanitized()` + shared accent resolution in `dialog/mod.rs`.
- Deduplicate `SYSTEM_SHORTCUTS`/`RESERVED_SYSTEM_CHORDS` in `shortcuts.rs` (using `TextKey` for `ShortcutConflict::System`), delegate `apply_style_with_accent` to `apply_accent_to_style` in `theme.rs`, fix copy-pasted doc headers and remove `#[allow(dead_code)]` wrappers in `batch/`, and use `serde_json = { workspace = true }` in `apps/desktop/Cargo.toml` `[build-dependencies]` to delete the 232-line hand-rolled JSON parser in `apps/desktop/build.rs` (keeping `cargo deny` clean since `serde_json` is already in `[workspace.dependencies]`).

## Risks / Trade-offs

- [Changing `App` field structure touches many `apps/desktop/src/app/tests/` helpers] -> Keep concise helper accessors on `App` (or update test fixtures systematically) and run the entire `eqntide-desktop` test suite after every task group.
- [Removing mid-frame `process_events` from `sync_render` could affect tests expecting an event queued during a frame to drain immediately] -> Audit `canvas_input_tests`, `session_tests`, and `batch_settings_tests` carefully; keep `sync_render` updating render state immediately while background events drain on the normal frame tick.
- [Adding `serde_json` to `[build-dependencies]` touches `apps/desktop/Cargo.toml`] -> Run `cargo deny --all-features --workspace --locked check advisories licenses bans sources` and `python3 scripts/checks/check_workspace.py` to confirm dependency policy compliance.
