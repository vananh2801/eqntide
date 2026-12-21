# Design

## Context

See [proposal.md](./proposal.md) for motivation. The EqnTide desktop crate (`apps/desktop`) runs on `egui`/`eframe`, enforces `#![forbid(unsafe_code)]`, and enforces `--locked` workspace dependency hygiene via `cargo-deny`. Both bundled UI fonts (`Nunito-Regular.ttf` and `JetBrainsMonoNL-Regular.ttf`) already cover 100% of Vietnamese diacritic and Cyrillic code points, so no additional font assets are needed for English, Vietnamese, and Russian.

All UI strings across `apps/desktop/src/` and all ~440+ unique labels in `crates/eqntide/src/catalog/lookup.rs` (`ENTRIES`, `SYMBOLS`, `COMMANDS`) plus `UI_GROUPS` and `SYSTEM_SHORTCUTS` are currently hardcoded English string literals.

## Goals / Non-Goals

**Goals:**
- Establish a clean, developer-friendly `locales/` layout where adding a language, editing copy, or deleting an unused key is localized to JSON files and verified automatically at compile/test time.
- Keep zero runtime overhead per frame (`&'static str` table lookups; dynamic strings only allocate when interpolating `{placeholder}` arguments).
- Introduce **zero** new Cargo dependencies (preserving `Cargo.lock` and `cargo-deny`).
- Support live UI language switching in Settings (including window title via `ViewportCommand::Title`) with persisted `language` preference defaulting to `"en"`.
- Keep `eqntide` core crate (`crates/eqntide`) UI-agnostic: catalog entries keep their canonical English identifiers/labels, and `apps/desktop` maps them via `locales/<lang>/palette.json`.

**Non-Goals:**
- Localizing Office/WPS add-ins or VBA macros (explicitly out of scope).
- Automatic OS locale detection (`Auto (System)`); English is always the explicit default unless changed by the user.
- Pluralization grammar engines (ICU/Fluent) or RTL text shaping (not required for `en`/`vi`, and can be layered later if needed).

## Decisions

1. **Single-source-of-truth `locales/` layout**
   ```text
   locales/
     manifest.json          # Ordered array: [{ "code": "en", "name": "English" }, { "code": "vi", "name": "Tiếng Việt" }, { "code": "ru", "name": "Русский" }]
     en/
       desktop.json         # Flat dot-namespaced keys: { "settings.appearance.title": "Appearance", ... }
       palette.json         # { "groups": { "Fractions": "Fractions & Radicals", ... }, "labels": { "Fraction": "Fraction", ... } }
     vi/
       desktop.json
       palette.json
     ru/
       desktop.json
       palette.json
   ```
   - *Rationale*: Flat dot-namespaced JSON objects are trivial to grep, sort, diff, and translate with zero nesting ambiguity. Splitting `desktop.json` and `palette.json` keeps diffs clean and makes catalog coverage tests straightforward.
   - *Alternative*: Putting translations inside Rust source files makes external translation/maintenance harder and splits strings across modules.

2. **Compile-time codegen in `apps/desktop/build.rs` with a small self-contained JSON parser**
   - *Rationale*: `apps/desktop/build.rs` already exists. Adding a small, safe, zero-dependency JSON parser for `manifest.json`, `desktop.json`, and `palette.json` avoids modifying `Cargo.toml`/`Cargo.lock` completely, emits `cargo:rerun-if-changed` for every locale file, and generates `$OUT_DIR/i18n_gen.rs` containing:
     - `pub(crate) enum Language { En, Vi, ... }` with `ALL`, `DEFAULT`, `code()`, `native_name()`, `from_code()`, and `Serialize`/`Deserialize` (via `"en"`, `"vi"` codes).
     - `pub(crate) enum TextKey { ... }` generated directly from `locales/en/desktop.json` keys (converted to `PascalCase` variant names).
     - Static lookup functions `lookup_text(lang: Language, key: TextKey) -> &'static str` (falling back to English for missing keys in non-English locales), `lookup_palette_group(lang: Language, group_id: &str) -> Option<&'static str>`, and `lookup_palette_label(lang: Language, canonical_label: &str) -> Option<&'static str>`.
   - *Validation at build time*: Fails the build if `manifest.json` lacks `"en"`, contains duplicate codes, if any JSON file is malformed or has duplicate keys, or if a non-English `desktop.json` contains an unknown key not present in `locales/en/desktop.json` or mismatched `{placeholder}` tokens.
   - *Alternative*: Runtime `serde_json` + `OnceLock` still requires manually maintaining a Rust `TextKey` enum in sync with JSON keys; build-time codegen eliminates that duplication completely!

3. **Formatting helper for parameterized strings (`t_fmt`)**
   - *Rationale*: Parameterized messages like `"Converted {converted} of {total} files"` use named `{key}` placeholders replaced by `i18n::format_template(lang, TextKey::..., &[("converted", ...), ("total", ...)])`. Named placeholders allow translators to reorder words naturally across languages (e.g., Vietnamese word order vs English word order).

4. **Settings card placement and layout**
   - *Rationale*: Place the **Language** card directly after **Appearance** (`Light` / `Dark`) in `settings_ui.rs`, using `ui.horizontal_wrapped(...)` with `with_selectable_style` + `standard_button` so 2 languages look identical to `Light` / `Dark` and future languages wrap cleanly without overflowing `MIN_WINDOW_SIZE`.

5. **Settings persistence (`language` key)**
   - *Rationale*: Add `pub(crate) language: Language` to `Settings` (default `Language::En`) and register `"language"` in `SETTINGS_SCHEMA` (`apps/desktop/src/settings/schema.rs`) using `parse_or_default::<Language>`. Unknown/wrong-type values safely default to `Language::En` without affecting other fields, and existing migration/reconciliation logic handles it automatically.

6. **Catalog / Palette label localization without touching `crates/eqntide` core**
   - *Rationale*: `palette.rs` and `shortcuts.rs` expose canonical English labels from `eqntide::catalog`. `apps/desktop/src/i18n` provides `palette_group_label(lang, group_id)` and `palette_item_label(lang, canonical_label)` with fallback to the canonical English string. In Keyboard Shortcuts search and slash-command completion, matching checks both the localized label and the canonical English label + LaTeX source.
   - *Completeness guard*: Unit tests iterate over every `UI_GROUPS`, `ENTRIES`, `SYMBOLS`, and `COMMANDS` entry and assert `locales/en/palette.json` and `locales/vi/palette.json` cover 100% of them.

7. **Unified English and Vietnamese UI & mathematical glossary**
   - *Rationale*: Standardizing recurring terms across `locales/en/desktop.json`, `locales/vi/desktop.json`, and `locales/vi/palette.json` avoids drift where different views refer to the same widget differently (`Equation canvas` / `equation canvas`, `LaTeX source` / `LaTeX source box`, `palette item`, `shortcut`, `background image`, `solid background`, `pinned formula` / `slot`; and matching Vietnamese terminology separating `Nhấp` for mouse clicks from `Nhấn` for keyboard presses).

## Risks / Trade-offs

- [Longer Vietnamese button labels clipping in compact toolbars or dialogs] → Review fixed widths (such as `SHORTCUT_CAPTURE_BUTTON_WIDTH`, `label_width` in opacity sliders, sidebar/status bar buttons, and modal buttons) and use flexible sizing or `min_size` so Vietnamese strings never clip or overflow at `MIN_WINDOW_SIZE`.
- [Existing desktop tests asserting exact English UI strings] → Because default language is `Language::En` and English strings match existing copy, existing tests remain green while new tests explicitly switch to `Language::Vi` and verify localized rendering, persistence, fallback, and completeness.
- [Parallel merge with `desktop-settings-tooltips`] → `desktop-settings-tooltips` can implement English tooltips on a clean helper/table in `settings_ui.rs` and `shortcuts_ui.rs`; once both changes integrate, tooltip strings live in `locales/{en,vi}/desktop.json` and are looked up via `TextKey`.
