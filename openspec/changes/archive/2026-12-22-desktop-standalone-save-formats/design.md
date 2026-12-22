# Design

## Context

See `proposal.md` for motivation and scope. Currently:
- Standalone saving in `apps/desktop/src/app/session.rs` (`finish_session` and `draw_save_button`) opens an `rfd::FileDialog` hardcoded to `*.mathml` / `equation.mathml` and writes `self.editor.math().to_xml()` directly with `std::fs::write`.
- The `eqntide` core crate already provides `eqntide::apply_symbol_notation`, `eqntide::render_preview` (8-bit indexed transparent-background black-glyph PNG at `PX_PER_PT = 8.0` / 576 DPI), and `eqntide::render_emf` (font-independent vector EMF with automatic MTEF 5.0 embedding via `EMR_COMMENT`, falling back to vector-only EMF if MTEF encoding fails).
- `apps/desktop` enforces `#![forbid(unsafe_code)]`, uses `rfd = "0.18"` for native save dialogs, persists preferences via a declarative schema in `apps/desktop/src/settings/schema.rs`, validates compile-time locale parity across `locales/{en,vi,ru}/desktop.json` via `apps/desktop/build.rs`, and already bundles `assets/icons/sources/tabler/chevron-down.svg`.
- Both the Pinned Formulas picker (`apps/desktop/src/app/pins/popup.rs`, `view.rs`) and Equation canvas command completion popup (`apps/desktop/src/app/keyboard/completion.rs`) use `egui::Area` (`Order::Foreground`, `constrain(true)`) wrapping `egui::Frame::popup(ui.style())` with `with_selectable_style` + `CONTROL_CORNER_RADIUS` rows.

## Goals / Non-Goals

**Goals:**
- Provide a reliable, cross-platform (Windows, macOS, Linux) standalone format selector for `PNG`, `EMF`, and `MathML` with zero new crate dependencies.
- Keep the single-row editor footer compact enough to fit `MIN_WINDOW_SIZE` (`1058 x 570`) across `en`, `vi`, and `ru`.
- Match the visual polish of existing desktop popups (Pinned Formulas and LaTeX command completion) for corner radii, spacing, selection tint, and hover states.
- Render exported PNG/EMF files with the user's active `symbol_notation` and footer `font_pt`, complete missing extensions, and write output atomically via `tempfile`.
- Persist the chosen standalone save format cleanly through `SETTINGS_SCHEMA` without affecting Office session saves.

**Non-Goals:**
- Adding a PNG background-color picker (PNG export is intentionally black on transparent background).
- Changing Office add-in session save behavior (`Save & Return to Document` stays a single primary button).
- Introducing new formats (e.g., SVG/PDF) or changing the `eqntide` rendering engine's DPI or EMF layout rules.
- Supporting multi-format batch export from the standalone Save button.

## Decisions

### 1. In-app split button + format popup instead of multi-filter OS Save Dialog
- **Decision:** Use a GitHub-style primary split button (`[ Save PNG | v ]`) where the user selects `PNG`, `EMF`, or `MathML` inside an in-app popup before opening a single-filter `rfd::FileDialog`.
- **Rationale:** Inspection of `rfd 0.18` shows `FileDialog::save_file()` returns only `Option<PathBuf>` and discards the selected filter index (`current_filter`) on Linux (`xdg-desktop-portal` / GTK / Zenity), where switching filters in the OS dialog does not rewrite the filename extension. An in-app split button guarantees identical, predictable format selection across Windows, macOS, and Linux without adding D-Bus crates or violating `#![forbid(unsafe_code)]`.
- **Alternatives considered:**
  - *Single button with 3 OS dialog filters*: Fails silently on Linux whenever the user switches the dropdown without manually editing the filename extension.
  - *Separate ComboBox next to the Save button*: Takes more horizontal width in the `1058px`-minimum footer (especially in Russian/Vietnamese) and visually competes with the output target toggle (`MathType` / `OMML`).

### 2. Format selection switches mode without immediately launching Save (Type A)
- **Decision:** Clicking `PNG`, `EMF`, or `MathML` in the popup updates `self.persisted.save_format`, marks `self.settings_dirty = true`, closes the popup, and restores editor focus without opening the save dialog.
- **Rationale:** Because the primary half displays the active format (`Save PNG` / `Save EMF` / `Save MathML`), switching the format first makes the split button predictable and lets users confirm or trigger via click or `Ctrl+S`.
- **Alternatives considered:**
  - *Switch and immediately open Save dialog*: Surprising when users only want to change their default format, and makes accidental dialog triggers harder to avoid.

### 3. Split-button geometry and popup visual parity
- **Decision:**
  - Add a reusable primary split-button helper in `apps/desktop/src/ui/widgets.rs` (or keep it tightly scoped alongside `primary_button`) rendering two adjacent `30px`-tall primary-styled segments with `0px` horizontal gap:
    - Left segment: outer-left corner radius (`nw: 6, sw: 6, ne: 0, se: 0`), primary label (`Save PNG` / `Save EMF` / `Save MathML`), tooltip containing `Ctrl+S`.
    - Divider: `1px` vertical stroke along the seam using a subtle alpha of `tokens.primary_fg` (or muted border when disabled) so it stays legible on both Light/Dark and custom background accents.
    - Right segment: outer-right corner radius (`nw: 0, sw: 0, ne: 6, se: 6`), fixed width (~`28px`–`30px`), centered `chevron-down` icon tinted with `tokens.primary_fg` (or `tokens.text_primary` when disabled), independent hover/press state, localized tooltip for choosing save format.
  - Render the format menu via `egui::Area::new(egui::Id::unique("standalone-save-format-popup"))` with `.order(egui::Order::Foreground)`, `.pivot(egui::Align2::RIGHT_BOTTOM)`, `.fixed_pos(split_rect.right_top() - egui::Vec2::new(0.0, 6.0))`, `.constrain(true)`, and `egui::Frame::popup(ui.style())`.
  - Render each of the 3 options (`PNG`, `EMF`, `MathML`) as a full-width `egui::Button::selectable(selected, label).corner_radius(theme::CONTROL_CORNER_RADIUS)` wrapped in `ui::widgets::with_selectable_style(ui, tokens, selected, ...)`, matching Pinned Formulas (`pins/popup.rs`) and LaTeX command completion (`keyboard/completion.rs`).
  - Track popup open state on `App` (`save_format_menu_open: bool`) and dismiss on: option click, second click on chevron, click outside both popup and chevron, `Esc` (consuming `Esc` so modals/other handlers do not fire simultaneously), entering an Office session, switching away from the Editor tab, or any condition that disables Save (`!can_save() || draft_dirty || command_input.is_some()`).

### 4. Standalone export rendering, extension normalization, and atomic write
- **Decision:** Extract a dedicated standalone export helper module or helper functions in `apps/desktop/src/app/session.rs` (keeping `finish_session` concise and testable without spawning native OS dialogs in unit tests):
  - Pure payload builder: `encode_standalone_export(math: &MathNode, font_pt: f32, symbol_notation: SymbolNotation, format: StandaloneSaveFormat) -> Result<Vec<u8>, String>`:
    - `Png`: `apply_symbol_notation(math, symbol_notation)` -> `eqntide::render_preview(&display_math, font_pt)` -> `preview.png`.
    - `Emf`: `apply_symbol_notation(math, symbol_notation)` -> `eqntide::render_emf(&display_math, font_pt)` -> `emf_preview.emf`.
    - `Mathml`: `math.to_xml().into_bytes()`.
  - Path normalization helper: `ensure_export_extension(path: PathBuf, format: StandaloneSaveFormat) -> PathBuf` appends `.png` / `.emf` / `.mathml` whenever `path.extension().is_none()`.
  - Atomic disk writer: create a `tempfile::NamedTempFile::new_in(parent_dir)`, `write_all(&bytes)`, `flush()`, and `persist(&target_path)` so write errors never truncate or corrupt an existing destination file.
  - Background worker thread runs `encode_standalone_export` + atomic write and sends `Event::Finished(result)` back to the existing event handler, preserving dirty-state reset, close-modal continuation, and correlated error reporting.

### 5. Persisted `StandaloneSaveFormat` setting
- **Decision:** Add `StandaloneSaveFormat` (`#[serde(rename_all = "lowercase")]`, `#[default] Png`, `Emf`, `Mathml`) in `apps/desktop/src/settings/mod.rs`, add `pub(crate) save_format: StandaloneSaveFormat` to `Settings`, and register `"save_format"` in `SETTINGS_SCHEMA` using `parse_or_default::<StandaloneSaveFormat>`.
- **Rationale:** Matches existing discrete enums (`ThemeMode`, `IconStyle`, `BackgroundMode`, `StartupFocus`) in `SETTINGS_SCHEMA`, automatically inherits per-field fault-tolerant deserialization, drift reconciliation, versioned migration, and immediate atomic save via `settings_dirty` + `flush_settings()`.

### 6. Localization keys
- **Decision:** Add complete `en`, `vi`, and `ru` keys in `locales/{en,vi,ru}/desktop.json`:
  - Button labels & tooltips: `session.save_png`, `session.save_png_tooltip`, `session.save_emf`, `session.save_emf_tooltip` (reusing existing `session.save_mathml`, `session.save_mathml_tooltip`), plus `session.save_format_tooltip` (for the chevron toggle).
  - Format menu items & file dialog filters: `session.save_format_png`, `session.save_format_emf`, `session.save_format_mathml`, `session.png_filter`, `session.emf_filter` (reusing existing `session.mathml_filter`).

## Risks / Trade-offs

- **[Footer horizontal fit at `1058 x 570` in `vi`/`ru`]** -> Split button adds ~28–30px for the chevron segment, while `"Save PNG"` / `"Save EMF"` are shorter than `"Save MathML"` and `"Save MathML"` stays within the existing margin. Verify single-row non-overlapping fit at `1058 x 570` for `Save PNG`, `Save EMF`, and `Save MathML` across `en`, `vi`, and `ru` in desktop layout tests.
- **[Popup click/Escape races with canvas keyboard and focus restoration]** -> Handle popup `Esc` and outside-click dismissal before canvas keyboard routing (and suppress canvas keyboard input while `save_format_menu_open` is true, just like `mode_popup` and `pins`), restoring `active_editor_focus` when closing.
- **[Existing desktop tests hardcoding `"Save MathML"`]** -> Several layout, theme, shortcut, and i18n tests search for `"Save MathML"` in default standalone state; update them to expect `"Save PNG"` by default and add dedicated tests for format switching and `"Save EMF"` / `"Save MathML"`.
- **[`eqntide::render_emf` on equations with MTEF-unsupported constructs]** -> `render_emf` already catches `mathml_to_mtef_bytes` errors and falls back to vector EMF without embedded MTEF, so EMF export still succeeds cleanly for all renderable equations.

## Migration Plan

- Existing `settings.<version>.json` files lacking `save_format` load cleanly via `SETTINGS_SCHEMA` with default `StandaloneSaveFormat::Png` and reconcile on save without disrupting any existing preferences.
- No external service, bridge protocol, or add-in payload changes are required.
