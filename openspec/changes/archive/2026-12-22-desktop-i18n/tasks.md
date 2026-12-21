# Tasks

## 1. Locale Infrastructure & Build Codegen

- [x] 1.1 Create `locales/manifest.json` (`en` default + `vi`), `locales/en/{desktop,palette}.json`, and `locales/vi/{desktop,palette}.json` scaffolding, and extend `apps/desktop/build.rs` with a zero-dependency JSON parser and code generator emitting `$OUT_DIR/i18n_gen.rs` (`Language`, `TextKey`, static lookup tables with English fallback, and build-time key/placeholder validation); verify `cargo check -p eqntide-desktop` succeeds.
- [x] 1.2 Create `apps/desktop/src/i18n/mod.rs` exposing `Language`, `TextKey`, `text`, `format_text`, `palette_group_label`, and `palette_item_label`, plus unit tests verifying locale manifest loading, per-key fallback, placeholder parity, and 100% `catalog` + `UI_GROUPS` coverage; verify `cargo test -p eqntide-desktop i18n` passes.

## 2. Settings Persistence & Language Selector UI

- [x] 2.1 Add `language: Language` (default `Language::En`) to `Settings` and `SETTINGS_SCHEMA` (`apps/desktop/src/settings/{mod.rs,schema.rs}`), wire live language switching (including window title via `ViewportCommand::Title`) in `App`, and add the **Language** selectable-button card directly after **Appearance** in `apps/desktop/src/app/settings_ui.rs` with tooltips on each language button; verify settings persistence and migration unit tests pass.

## 3. Full Desktop UI & Palette Localization

- [x] 3.1 Populate complete English, Vietnamese, and Russian translations in `locales/{en,vi,ru}/palette.json` and `locales/{en,vi,ru}/desktop.json` covering every `UI_GROUPS`, `ENTRIES`, `SYMBOLS`, `COMMANDS`, and desktop UI label; verify the automated catalog completeness test passes with zero missing labels.
- [x] 3.2 Localize Settings, Keyboard Shortcuts (including `SYSTEM_SHORTCUTS`, conflict dialogs, and dual English/localized search matching), About, and Update status UI (`settings_ui.rs`, `shortcuts_ui.rs`, `about_ui.rs`, `dialogs.rs`, `shortcuts.rs`, `update/`); verify `cargo test -p eqntide-desktop` passes.
- [x] 3.3 Localize Editor shell, navigation, status bar, Canvas, mode/completion popups, Palette ribbon/tooltips, Pinned formulas, and Batch DOCX converter (`shell.rs`, `mod.rs`, `events.rs`, `session.rs`, `background.rs`, `palette_ui.rs`, `palette_ribbon.rs`, `canvas/`, `keyboard/`, `pins/`, `batch_*.rs`, `ui/`); verify `cargo test -p eqntide-desktop` passes.

## 4. Integration Tests & Full Verification

- [x] 4.1 Add desktop UI and persistence tests covering Vietnamese rendering across Settings/Editor/Batch/About/Palette/Shortcuts, live language switching without restart, persistence/migration/invalid-fallback of `language`, and dual-language shortcut/command search; verify `cargo test -p eqntide-desktop` passes.
- [x] 4.2 Run full workspace pre-commit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm zero warnings.
