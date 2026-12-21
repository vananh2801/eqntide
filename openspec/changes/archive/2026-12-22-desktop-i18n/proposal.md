# Proposal

## Why

The EqnTide desktop application currently hardcodes all user-facing strings in English across UI views, dialogs, tooltips, status messages, and palette/shortcut labels. Adding a persisted **Language** setting with full English, Vietnamese, and Russian localization—backed by an extensible, single-source-of-truth `locales/` architecture—lets users work natively in their language while making it effortless for developers to edit, add, or remove languages and text keys in the future.

## What Changes

- Introduce a single-source-of-truth `locales/` directory (`locales/manifest.json` plus per-language `desktop.json` and `palette.json` files) compiled at build time (`apps/desktop/build.rs`) into zero-allocation typed Rust localization tables (`apps/desktop/src/i18n/`) with compile-time key validation, placeholder checks, and automatic per-key fallback to English.
- Add a persisted `language` preference (`"en"` default, `"vi"`, `"ru"`, extensible to any locale registered in `locales/manifest.json`) to `Settings` (`settings.<version>.json`) with per-field fault-tolerant deserialization, versioned migration, and immediate atomic save.
- Add a **Language** option card in the desktop **Settings** tab directly after **Appearance** (`Light` / `Dark`), using selectable option buttons consistent with the other Settings controls and live-updating the entire desktop UI (including the window title) immediately without restart.
- Localize **all** user-facing strings in the desktop application into English (`en`), Vietnamese (`vi`), and Russian (`ru`): navigation chrome, editor toolbar/canvas/mode popups, pinned formulas, batch DOCX converter, Settings (including option tooltips and Keyboard Shortcuts), About & update checks, modal dialogs, status/error messages, palette category names, and every catalog symbol/template/command label.
- Keep Office/WPS add-ins and VBA macros out of scope (Desktop App only).

## Capabilities

### New Capabilities
- `desktop-i18n`: Extensible desktop localization architecture (`locales/` manifest + JSON catalogs, compile-time typed keys, per-key English fallback, live UI language switching, and full English/Vietnamese coverage across desktop UI and catalog labels).

### Modified Capabilities
- `desktop-settings-persistence`: Persist, migrate, reconcile, and fault-tolerantly validate the `language` preference (defaulting to `"en"`) in `settings.<version>.json`.

## Impact

- New files: `locales/manifest.json`, `locales/en/{desktop,palette}.json`, `locales/vi/{desktop,palette}.json`, `locales/ru/{desktop,palette}.json`, `apps/desktop/src/i18n/`.
- Modified files: `apps/desktop/build.rs`, `apps/desktop/src/settings/{mod.rs,schema.rs}`, and desktop UI modules under `apps/desktop/src/app/`, `apps/desktop/src/batch/`, `apps/desktop/src/palette.rs`, `apps/desktop/src/shortcuts.rs`, `apps/desktop/src/ui/`, `apps/desktop/src/update/`.
- Zero new Cargo dependencies (preserving `Cargo.lock` and `cargo-deny` policy) and zero `unsafe` code.
- Bundled UI fonts (`Nunito-Regular.ttf` and `JetBrainsMonoNL-Regular.ttf`) already cover 100% of Vietnamese diacritics and Cyrillic characters.
