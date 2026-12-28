# Tasks

## 1. Decompose `App` State & Remove Settings Mirroring

- [x] 1.1 Replace `App.tab: usize` with typed `AppTab` and `App.target: String` with a typed target enum, eliminate all 19 mirrored `Settings` fields on `App` so `self.persisted` is the single source of truth, and replace duplicated modal-blocking checks in `app/shell/mod.rs` with `self.has_blocking_modal()`; verify with `cargo test -p eqntide-desktop --locked`.
- [x] 1.2 Group remaining flat `App` fields in `apps/desktop/src/app/mod.rs` into cohesive subsystem sub-state structs (e.g., session, canvas render, background, navigation, update) while keeping `impl App` methods in their matching submodules; verify with `cargo test -p eqntide-desktop --locked`.

## 2. Eliminate Mid-Frame Re-Entrant Event Draining & Reverse-Matched Error Strings

- [x] 2.1 Refactor `sync_render` / `request_render` in `apps/desktop/src/app/events.rs` so synchronous canvas rendering applies its result directly without calling `process_events(ctx)` mid-frame, and split the monolithic `process_events` match into per-subsystem handlers; verify with `cargo test -p eqntide-desktop --locked`.
- [x] 2.2 Replace English string reverse-matching in `apps/desktop/src/app/session.rs::localize_status_message` with structured localized status/error messages (`TextKey` + args), ensuring session and background worker errors localize cleanly across `en`/`vi`/`ru`; add unit tests and verify with `cargo test -p eqntide-desktop --locked`.

## 3. Share Window Runner Helpers & Fix Dialog Settings Sanitization

- [x] 3.1 Eliminate duplicate startup `wgpu` probing between `bootstrap.rs` and `wgpu_runner.rs`, share cover-crop geometry between `app/background.rs` and `software_painter.rs`, share IME state deduplication between `wgpu_runner.rs` and Glow `App`, share viewport/icon construction and Windows hidden-window `about_to_wait` rendering between `wgpu_runner` and `dialog/runner.rs`, and update `dialog/mod.rs` to call `Settings::sanitized()` and shared adaptive accent resolution; add unit tests in `dialog/tests.rs` and verify with `cargo test -p eqntide-desktop --locked`.

## 4. Clean Up `shortcuts.rs`, `theme.rs`, `batch/`, and `build.rs`

- [x] 4.1 Deduplicate `SYSTEM_SHORTCUTS`/`RESERVED_SYSTEM_CHORDS` (and switch `ShortcutConflict::System` to `TextKey`) in `apps/desktop/src/shortcuts.rs`, delegate `apply_style_with_accent` to `apply_accent_to_style` in `apps/desktop/src/theme.rs`, and clean up fragmented/dead wrappers and copy-pasted doc headers in `apps/desktop/src/batch/`; verify with `cargo test -p eqntide-desktop --locked`.
- [x] 4.2 Add `serde_json = { workspace = true }` to `[build-dependencies]` in `apps/desktop/Cargo.toml`, replace the 232-line hand-rolled JSON parser in `apps/desktop/build.rs` with `serde_json`, align `build.rs` locale-code validation with `scripts/sync_addin_locales.py`, and verify with `cargo test -p eqntide-desktop --locked`, `cargo deny --all-features --workspace --locked check advisories licenses bans sources`, and `python3 scripts/checks/check_workspace.py`.

## 5. Workspace Verification

- [x] 5.1 Update `docs/CODING_CONVENTIONS.md` if desktop module boundaries changed and pass all four workspace precommit gates (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`).
