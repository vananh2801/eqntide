# Proposal

## Why

`apps/desktop/src/app/mod.rs` has grown into a 115-field God struct (`107 pub(super)` fields mutated across 54 `impl App` blocks in 52 files) with 19 fields manually mirrored against `App.persisted: Settings`, primitive `tab: usize` / `target: String` state, re-entrant `sync_render -> process_events` draining mid-frame, and English string reverse-matching (`localize_status_message`) for worker errors. Alongside `App`, three separate window/event-loop runners (`wgpu_runner`, `dialog/runner.rs`, and `eframe` Glow) duplicate startup adapter probing, cover-crop math, IME deduplication, and Windows hidden-window workarounds, while `dialog/mod.rs` loads `settings.json` without sanitization and `build.rs` hand-rolls a 232-line JSON parser despite `serde_json` being in workspace dependencies.

## What Changes

- Decompose `App` into cohesive sub-state structs, eliminate the 19 mirrored `Settings` fields so `Settings` is the single source of truth, and replace primitive `tab: usize` / `target: String` fields with typed enums (`AppTab`, `DocumentTarget`).
- Remove mid-frame re-entrant `process_events` draining from `sync_render`, separate synchronous canvas rendering from background event dispatch, and replace worker English error reverse-matching (`localize_status_message`) with structured localized error keys.
- Share common window/rendering helpers across `wgpu_runner`, `dialog/runner.rs`, and Glow (single startup `wgpu` probe, cover-crop geometry, IME deduplication, Windows hidden-window workaround, and `Settings::sanitized()` + adaptive accent resolution in `dialog/`).
- Clean up supporting desktop modules: deduplicate `SYSTEM_SHORTCUTS`/`RESERVED_SYSTEM_CHORDS` and use `TextKey` conflicts in `shortcuts.rs`, remove duplicated accent styling in `theme.rs`, consolidate fragmented `batch/` files and fix copy-pasted module doc headers, and replace the hand-rolled JSON parser in `apps/desktop/build.rs` with workspace `serde_json`.

## Capabilities

### New Capabilities
<!-- None; refactors desktop architecture while fixing settings sanitization and structured localization parity. -->

### Modified Capabilities
- `desktop-modal-dialogs`: Ensure standalone `--dialog` startup applies `Settings::sanitized()` and shares adaptive accent resolution with the main desktop window.
- `desktop-i18n`: Route desktop worker and status errors through structured `TextKey` diagnostics rather than reverse-matching raw English strings.

## Impact

- Affects `apps/desktop/src/{app,batch,bootstrap,dialog,renderer,shortcuts,software_painter,theme,wgpu_runner}*` and `apps/desktop/build.rs`.
- Depends on Wave 1 (`unify-desktop-completion`) and Wave 2 (`align-service-cli-and-bridge`) landing first so `App` state and batch contracts are settled before restructuring.
- Detailed `specs/`, `design.md`, and `tasks.md` will be authored once Wave 1 is archived.
