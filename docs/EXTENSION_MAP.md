# EqnTide Extension Map (Single-Owner Hook Points)

Consult this map **before** creating any new folder, module, registry, or helper, and check [DECISIONS.md](DECISIONS.md) so you do not re-introduce rejected UI/UX or technical approaches.
Prefer extending the existing single-owner registries below instead of building parallel parsers, catalogs, UI frames, or add-in utilities.

## 1. Crate Ownership Boundaries (One-Way Dependencies)

```text
crates/eqntide          (pure headless math/conversion engine; NO UI, HTTP, or CLI deps)
  ^-- crates/eqntide-editor   (UI-independent formula editor tree & caret ops)
  ^-- crates/eqntide-bridge   (local HTTP/session/artifact adapter for Office & WPS)
  ^-- apps/cli                (CLI entry point; uses eqntide + eqntide-bridge)
  ^-- apps/desktop            (egui/wgpu/software app; uses eqntide + editor + bridge)
```

Never place conversion/parsing logic in `apps/desktop` or `crates/eqntide-bridge`, and never add HTTP/CLI/GUI dependencies to `crates/eqntide` or `crates/eqntide-editor`.

## 2. Adding LaTeX Commands, Symbols, or Notation Packages (e.g. Physics, Chemistry)

Extend the shared pipeline in order — **do not** create a parallel parser or separate command catalog:

1. **Symbols & embellishments**: `crates/eqntide/src/symbols/` (`commands.rs`, `operators.rs`, `embellishments.rs`, `arrows.rs`, `relations.rs`, etc.).
2. **LaTeX package extensions**: `crates/eqntide/src/latex/extensions/` (`mod.rs`, `measurement.rs`, `units.rs`, `nuclear.rs`, `operators.rs`, `native.rs`, `export.rs`, `scan.rs`) and `crates/eqntide/src/latex/validation.rs`.
3. **Shared catalog & completion**: `crates/eqntide/src/catalog/` (`templates.rs`, `lookup.rs`, `units.rs`, `tikz.rs`) — single source of truth shared by Equation palette, LaTeX completion, and TikZ math completion.
4. **Codecs (only if new MathML node/style/accent semantics are introduced)**:
   - `crates/eqntide/src/omml/encode/` & `crates/eqntide/src/omml/decode/`
   - `crates/eqntide/src/mtef/encode/` & `crates/eqntide/src/mtef/decode/` & `crates/eqntide/src/mtef/charmap.rs`
   - `crates/eqntide/src/mathml_to_latex/`
   - `crates/eqntide/src/render/layout/` (only when box/accent geometry changes)
5. **Desktop & TikZ exposure**:
   - Command completion & palette metadata: `apps/desktop/src/commands.rs`, `apps/desktop/src/palette.rs`, `locales/{en,vi,ru}/palette.json`.
   - TikZ package vocabulary/scanner: `apps/desktop/src/app/tikz/catalog.rs`, `apps/desktop/src/app/tikz/scanner.rs`, `apps/desktop/src/app/tikz/vocab/`.
6. **Palette icons (only when adding/changing palette buttons)**: `scripts/assets/palette_svg_builders.py` -> regenerate with `python3 scripts/assets/generate_palette_icons.py`.
7. **Verification fixtures**: Add rows to `crates/eqntide/tests/physics/forms.tsv` (or a sibling domain fixture under `crates/eqntide/tests/`) and test 12-direction roundtrips.

## 3. Adding Desktop UI Features (Tabs, Dialogs, Shortcuts, Preferences)

- **New tab**: Register declaratively in `apps/desktop/src/app/shell/tabs.rs` and `apps/desktop/src/app/zone_nav/spec.rs`; place tab state in `apps/desktop/src/app/state.rs` and feature view under `apps/desktop/src/app/<feature>/`.
- **Reusable widgets / modals / focus**: Extend `apps/desktop/src/ui/` (`ui::modal`, `ui::focus`, theme tokens in `apps/desktop/src/theme.rs`) rather than duplicating widget styling in `app/`.
- **Settings & shortcuts**: Schema/validation in `apps/desktop/src/settings/`, shortcuts in `apps/desktop/src/shortcuts.rs`, localized strings in `apps/desktop/src/i18n/`.
- **Background workers**: Report results only via `EventSender<Event>` (`apps/desktop/src/events.rs`); honor cancellation via `AtomicBool`.

## 4. Adding External Tools / Plugins (e.g. Ink-to-LaTeX, Local Compilers)

- Follow the existing local-tool pattern in `crates/eqntide/src/tikz/` (process isolation, timeouts, sanitized args, structured errors, no GPL-incompatible static linking).
- Keep plugin invocation contracts and sanitization in `crates/eqntide/` (or `apps/desktop/src/app/<feature>/` if desktop-only UI orchestration) so CLI/bridge can reuse the contract when needed.
- Persist user-configured executable paths/options in `apps/desktop/src/settings/` (never hardcode machine paths).

## 5. Adding Bridge Routes & Office/WPS Add-In Actions

- **Bridge routes & wire DTOs**: `crates/eqntide-bridge/src/protocol.rs`, `crates/eqntide-bridge/src/compute.rs`, and `crates/eqntide-bridge/src/server/` (`convert_routes.rs`, `session_routes.rs`, `tikz_routes.rs`, `dialog_routes.rs`).
- **Shared add-in assets & locales**: Edit source files once and sync via `python3 scripts/sync_addin_shared.py` and `python3 scripts/sync_addin_locales.py` (never hand-edit generated copies).
- **Word / PowerPoint VBA**: Edit `.bas` sources and shared helpers under `addins/word/`, `addins/powerpoint/`, `addins/shared/`, then rebuild `.dotm`/`.ppam` with `build_dotm.py` / `build_ppam.py`.
- **WPS Writer / Slides JS**: Edit `addins/wps-docs/` and `addins/wps-slides/` keeping `index.html` script order in sync with `tests/wps/entry_scripts.js`.

## 6. Test Placement Rule

- Keep new unit/integration test files focused (<400 lines).
- Do **not** append unrelated test cases to legacy multi-thousand-line files (such as `commands_cases.rs`, `server/tests.rs`, `pins/tests.rs`); create a sibling focused module in the existing `tests/` directory instead.
