# Design

## Context

This change applies seven targeted UI/UX refinements across `desktop/src/` to improve discoverability, reduce unnecessary control locking and warning noise, hide unused wallpaper sub-controls in `Solid` mode, and unify modal button labels and alignment without adding extra chrome. See `proposal.md` for motivation and the delta specs under `specs/` for exact behavioral requirements.

## Goals / Non-Goals

**Goals:**
- Indicate horizontal palette overflow via subtle edge fades without adding scrollbars or navigation buttons.
- Provide immediate `Type LaTeX here…` empty-state guidance and brisker `0.2s` tooltips on icon-only buttons.
- Allow adjusting `MathType`/`OMML`, `Font size`, and `Zoom` in the footer while `draft_dirty` is active, without risking canvas undo/redo clobbering the draft.
- Align status-bar compatibility warnings strictly with the active output target while keeping the bridge dot unchanged.
- Collapse `App background` image sub-controls when `Solid` mode is active.
- Unify modal action labels (`Save`/`Cancel` on Custom matrix; centered `Save`/`Discard`/`Cancel` on Finish current equation) and modal sizing.

**Non-Goals:**
- Changing the overall editor shell, sidebar grid, `Keyboard Shortcuts` card, `Batch DOCX` layout, or secondary tab widths.
- Altering the status bar bridge indicator's accent color.

## Decisions

1. **Palette overflow edge fades (`desktop/src/ui/widgets.rs`, `desktop/src/app/palette_ribbon.rs`)**
   - *Choice*: Disable `egui::ScrollArea`'s built-in `extreme_bg_color` fade (`scroll.fade.strength = 0.0`) inside `grid_ui` and paint a two-part indicator inside `viewport` along any clipped edge (`offset > 0.5` / `offset < max_offset - 0.5`): a `12px` solid `tokens.panel_bg` strip at the edge containing a centered `1.5px` directional chevron (`tokens.icon_tint(false, enabled).gamma_multiply(0.75)`), seamlessly joined to an inward `14px` linear-gradient `egui::Mesh` quad fading from `tokens.panel_bg` to `Color32::TRANSPARENT`.
   - *Rationale*: Using `tokens.panel_bg` as the fade target works seamlessly in both opaque solid themes and translucent image-background themes and uses zero layout space; registering a `Sense::click()` blocker over each active `12px` solid chevron strip prevents invisible covered tiles from showing tooltips or activating on click while leaving drag and wheel scrolling intact.
   - *Alternatives considered*: Arrow buttons or thin scrollbars were rejected because `desktop-palette-navigation` explicitly omits them to keep the 3-row ribbon minimal.

2. **Empty-state LaTeX hint & brisker tooltips (`desktop/src/app/canvas.rs`, `desktop/src/theme.rs`)**
   - *Choice*: Add `.hint_text(egui::RichText::new("Type LaTeX here…").font(egui::FontId::monospace(self.latex_font_pt)))` to `egui::TextEdit::multiline` in `draw_latex_panel`, and set `style.interaction.tooltip_delay = 0.2` in `ThemeTokens::apply_style_with_accent`.
   - *Rationale*: Passing `RichText` with `FontId::monospace(self.latex_font_pt)` ensures the hint renders in JetBrains Mono NL and scales in sync with `Ctrl+Wheel` zoom (`latex_font_pt`), while `egui::TextEdit` paints it using `visuals.weak_text_color()` across Ayu Light and Ayu Dark. `0.2s` tooltips avoid accidental flicker during fast cursor passes while eliminating the sluggish `0.5s` wait on 14 icon-only sidebar tiles.

3. **Selective footer gating during `draft_dirty` (`desktop/src/app/shell.rs`)**
   - *Choice*: In `draw_footer`, keep `MathType`/`OMML`, `Font size`, and `Zoom` directly inside the outer modal/`busy` `add_enabled_ui` block, and wrap only `Undo` and `Redo` in `ui.add_enabled_ui(!self.draft_dirty, ...)`. (`Save` already gates on `!self.draft_dirty` via `draw_save_button`.)
   - *Rationale*: Target selection, `font_pt`, and `zoom` do not mutate `self.editor` or `self.latex`, so keeping them interactive avoids freezing the footer while typing or fixing a LaTeX typo. `Undo`/`Redo` call `mark_canvas_changed()` which overwrites `self.latex`, so they must remain disabled while `draft_dirty` is true.

4. **Target-scoped status bar warnings (`desktop/src/app/shell.rs`)**
   - *Choice*: In `draw_status_bar`, when `self.target == "mathtype"`, check only `check_mathtype_unsupported` / `check_mathtype_unsupported_latex`, removing the secondary `or_else` check for `check_omml_unsupported`.
   - *Rationale*: When the user has explicitly selected `MathType`, emitting an error-colored OMML warning creates false alarm noise. Note that `OMML` mode still retains its helpful hint (`"Switch target to MathType to insert."`) when an OMML-unsupported construct is valid in MathType.

5. **Collapsible `App background` image sub-controls (`desktop/src/app/settings_ui.rs`)**
   - *Choice*: Render the `Solid` / `Image` toggle unconditionally, keep `self.background_error` directly underneath it (so import failures triggered from clicking `Image` while in `Solid` mode remain visible if `Solid` stays active), and wrap the thumbnail row, missing-file notice, `Match accent color to background`, `Overlay opacity`, and `Canvas opacity` inside `if self.background_mode == BackgroundMode::Image { ... }`.
   - *Rationale*: Keeps `Solid` mode clean and compact while keeping the one-click `Image` workflow (`spawn_background_picker()` when `background_image.is_none()`, or restoring an existing saved image when present) intact.

6. **Modal labels, alignment, and fitted width (`desktop/src/app/dialogs.rs`)**
   - *Choice*:
     - **Custom matrix**: Change `"Insert matrix"` to `"Save"` while keeping `right_to_left` layout (`[Cancel] [Save]` visually, with `Save` as `default_id` receiving initial focus).
     - **Finish current equation**: Change `"Discard / cancel session"` to `"Discard"` and `"Continue editing"` to `"Cancel"`. Use `modal::centered_button_row` in `desktop/src/ui/modal.rs` (measuring labels + `MODAL_BUTTON_PADDING` inside `ui.vertical_centered`) and set `.default_width(...)` / `min_width` around `260.0`–`280.0` DIP so the heading `"Finish current equation"` and the 3 compact buttons (`Save`, `Discard`, `Cancel`) sit symmetrically without clipping or excessive horizontal slack.
   - *Rationale*: Matches standard concise desktop modal phrasing (`Save` / `Discard` / `Cancel`) and preserves `Finish current equation`'s centered presentation while keeping `Custom matrix` right-aligned.

## Risks / Trade-offs

- **Existing UI test assertions**: Several tests in `desktop/src/app/tests/` assert exact button labels (`"Insert matrix"`, `"Discard / cancel session"`, `"Continue editing"`), `Solid`-mode visibility of `"Overlay opacity"` / `"Canvas opacity"`, `draft_dirty` footer disablement, and cross-target OMML warnings under `MathType`. → Update those existing tests to match the new specs and add assertions for the new behaviors.
- **Centered button row inside `egui::Modal` (`Finish current equation`)**: `egui::Layout::centered_and_justified` stretches buttons unless wrapped carefully; using an inner horizontal group sized to its natural content width inside `ui.vertical_centered` ensures `Save`, `Discard`, and `Cancel` remain compact (`MODAL_BUTTON_PADDING`) and truly centered.
