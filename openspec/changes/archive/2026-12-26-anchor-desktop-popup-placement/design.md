# Design

## Context

See `proposal.md` for motivation and the three affected desktop popups:

1. **Equation canvas `\command` popup** (`apps/desktop/src/app/keyboard/completion.rs`, invoked from `apps/desktop/src/app/canvas/painting.rs`): currently receives a pre-offset `Pos2` (`cursor.left_bottom() + (0, 6)`) every frame, always draws with `Align2::LEFT_TOP`, and relies on `egui::Area::constrain(true)` to push it back into the viewport. Because `egui::Area::constrain(true)` clamps against the popup's *live* height and *live* width (`TextWrapMode::Extend` with `min_width(240.0)`), the entire popup—including its top command textbox—shifts vertically and horizontally whenever the suggestion list changes length or label width.
2. **`LaTeX source` completion popup** (`apps/desktop/src/app/canvas/source_completion.rs`): currently calls `caret_popup_position` every frame using the *live* `caret_rect` and the *current* candidate list height (`candidates.len() * row_stride` when `<= 5`, 5-row height when `> 5`). In the bottom `LaTeX source` panel (`LATEX_PANEL_HEIGHT = 88.0`), tall lists flip above (`LEFT_BOTTOM`) while 1–2 item lists fit below and flip downward (`LEFT_TOP`), covering the footer controls, and each keystroke shifts `left` horizontally with the caret.
3. **Pinned formulas picker** (`apps/desktop/src/app/pins/placement.rs`, `apps/desktop/src/app/pins/popup.rs`, `apps/desktop/src/app/pins/mod.rs`): already latches `picker_caret` once and passes `PICKER_LIST_HEIGHT = 220.0` into `caret_popup_position`, but still recomputes `(anchor, pivot)` every frame from the live `width` (`preview_width + POPUP_OVERHEAD`). Deleting or modifying a wide formula while the picker stays open can shift the clamped left edge horizontally, and nothing locks the computed placement across frames.

All three popups render through `crate::ui::popup::anchored_area(id, anchor, pivot)` which sets `.order(Order::Foreground).pivot(pivot).fixed_pos(anchor).constrain(true)`.

## Goals / Non-Goals

**Goals:**
- Unify max-height caret placement calculation so every caret-anchored popup chooses its side from its maximum rendered height rather than its current item count.
- Freeze the Equation canvas `\command` popup's top-left origin (`Align2::LEFT_TOP`) for the entire open session so the command textbox never shifts vertically or horizontally.
- Freeze the `LaTeX source` completion popup's vertical direction (`above` vs `below`) and horizontal origin for the open session so narrowing or widening the list never flips sides or drifts rightward.
- Freeze the caret-anchored pinned-formulas picker's `(anchor, pivot)` for the open session while keeping footer-anchored right-edge placement intact and re-clamping gracefully on window resize.

**Non-Goals:**
- Changing the visual layout order of the Canvas `\command` popup (textbox remains at the top of the popup, followed by suggestions and hint).
- Changing footer-button pinned-formulas alignment (remains `Align2::RIGHT_BOTTOM` above the footer pin button's right edge).
- Changing suggestion filtering, ranking, keyboard navigation, scroll virtualization, or focus semantics.

## Decisions

### Decision 1: Shared max-height placement helpers with height-adaptive canvas anchoring
Expose cohesive caret-clipping and placement helpers in `apps/desktop/src/ui/popup.rs` built on `CARET_GAP = 6.0`, `VIEWPORT_MARGIN = 8.0`, and `TALL_CARET_HEIGHT_THRESHOLD = 44.0`:

- **Viewport caret clipping (`clip_caret_to_viewport`)**:
  - Clips `caret: Rect` to the scroll area's visible viewport (`ui.clip_rect()` inside `formula-scroll.show_viewport` or `latex-scroll.show`).
  - If `caret.intersects(viewport)`, returns `caret.intersect(viewport)`; otherwise clamps `caret` onto the nearest edge of `viewport`.
- **Source active-row bounds (`text_edit_caret_rect`)**:
  - Starts from `output.galley.pos_from_layout_cursor(&layout_cursor)` and expands vertically to cover the active `PlacedRow::rect()`, each glyph's `logical_rect()`, and non-negative `row.visuals.mesh_bounds`, translated by `output.galley_pos.to_vec2()` and clipped to the `latex-scroll` visible viewport.
  - Guarantees strict glyph clearance across all `LATEX_FONT_PT_RANGE` sizes (`8.0..=32.0` pt) and DPI scales.
- **Edge-pivoted max-height placement (`caret_popup_position`)** for `LaTeX source` completion, `Placement::Source` `Pins`, and normal-height (`<= 44.0` DIP) canvas `Pins`:
  - Inputs: `ui`, `caret: Rect`, `width: f32`, `max_inner_height: f32`.
  - Side selection uses `max_height = max_inner_height + margin.y` (never centered vertically on the line):
    - If `below >= max_height || below >= above`: `(pos2(left, caret.bottom() + CARET_GAP), Align2::LEFT_TOP)`
    - Else: `(pos2(left, caret.top() - CARET_GAP), Align2::LEFT_BOTTOM)`
  - Pixel-rounds the anchor via `round_to_pixels(ppp)`.
- **Height-adaptive `LEFT_TOP` placement (`caret_canvas_command_position`)** for the Equation canvas `\command` popup:
  - When `visible_caret.height() <= TALL_CARET_HEIGHT_THRESHOLD` (`<= 44.0` DIP, normal inline caret or empty `[ ]` placeholder), delegates to `caret_popup_top_left`:
    - Computes `left = visible_caret.left()` clamped to `bounds`, and places below (`top = (visible_caret.bottom() + CARET_GAP).min(max_top)`) when `below >= max_height || below >= above`, or above at max-height top edge (`top = (visible_caret.top() - CARET_GAP - max_height).max(bounds.top())`), locked `Align2::LEFT_TOP`.
  - When `visible_caret.height() > TALL_CARET_HEIGHT_THRESHOLD` (`> 44.0` DIP, tall integral/matrix caret), delegates to `caret_popup_aligned_top_left`:
    - Computes `left = (visible_caret.right() + CARET_GAP)` clamped to `bounds`, `top = (visible_caret.center().y - textbox_center_offset).clamp(bounds.top(), max_top)`, locked `Align2::LEFT_TOP`.
- **Height-adaptive canvas pin placement (`caret_canvas_pin_position`)** for Equation canvas `Pins` (`Placement::Canvas`):
  - When `visible_caret.height() <= TALL_CARET_HEIGHT_THRESHOLD`, delegates to `caret_popup_position` (below/above at `visible_caret.left()`).
  - When `visible_caret.height() > TALL_CARET_HEIGHT_THRESHOLD`, delegates to `caret_mid_popup_position` (beside at `visible_caret.right() + CARET_GAP`, anchored at `visible_caret.center().y`, `LEFT_TOP` below or `LEFT_BOTTOM` above).

*Rationale*: On the Equation canvas, normal inline carets and empty `[ ]` placeholders (`<= 44.0` DIP) sit comfortably below or above the popup (`visible_caret.left()`), preventing the popup from cutting `[ ]` placeholders in half or overlapping horizontal neighbors. Only when the caret spans a tall structure (`> 44.0` DIP, e.g., integrals or matrices) does placing the popup to the right of `visible_caret.center().y` keep the tall expression unobstructed while aligning the `\command` textbox with the visual midpoint; clipping to `formula-scroll` prevents off-screen portions of a tall caret from pulling the popup out of view. Clamping `top` against `max_height` guarantees `top + max_height <= bounds.bottom()` so `egui::Area::constrain(true)` never shifts the textbox when the list grows, shrinks, or hides (`Esc`). Conversely, `LaTeX source` popups sit at the bottom text box, so keeping `Align2::LEFT_BOTTOM` / `Align2::LEFT_TOP` with full active-row bounds guarantees the popup never covers the typed text line at any `latex_font_pt` or DPI scale.

*Alternative considered*: Always centering Equation canvas popups on `caret.center().y` regardless of height, or flipping the Canvas `\command` layout upside down when near the bottom. Rejected because centering on a short inline caret or empty `[ ]` placeholder makes the popup overlap/bisect the `[ ]` box horizontally, and flipping the Canvas `\command` layout breaks layout familiarity when top clamping keeps the textbox stationary.

### Decision 2: Shared fixed width (`LATEX_POPUP_WIDTH = 400.0`), 5-row max viewport, standard row spacing, and single-line ellipsis truncation
Define `pub(crate) const LATEX_POPUP_WIDTH: f32 = 400.0;`, `pub(crate) const LATEX_POPUP_MAX_VISIBLE_ROWS: usize = 5;`, `latex_popup_list_max_height(row_height, item_spacing_y)` (`5.0 * row_height + 4.0 * item_spacing_y`), and shared single-line row helpers in `apps/desktop/src/ui/popup.rs`, paired with `crate::ui::scroll::button_row_height(ui)` (`(text_style_height(Button) + button_padding.y * 2.0).max(interact_size.y)`) and the standard theme `ui.spacing().item_spacing.y` and `ui.spacing().button_padding`. Both the Equation canvas `\command` popup and the `LaTeX source` completion popup compute `width` once before anchor calculation, pass `width` into placement and `clamp_locked_placement` so `anchor.x + width + margin.x <= bounds.right()` is guaranteed up front, set `ui.set_width(width)` / `ui.set_max_width(width)` and `ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate)` inside the popup frame, switch to a scrollable viewport only when `candidates.len() > LATEX_POPUP_MAX_VISIBLE_ROWS` (`> 5`) with `ScrollBarVisibility::AlwaysVisible` and explicit `row_width` excluding the scrollbar gutter, sanitize any line breaks in suggestion display text, and apply `.truncate()` on rows, hints, and zero-match labels so overflowing content truncates on a single line with `…` instead of wrapping to multiple lines or overlapping the scrollbar. Pinned formulas (`pins/popup.rs`) retain their existing row height and spacing untouched.

*Rationale*: Dynamic content-based width measurement caused the Equation canvas `\command` popup and its textbox to expand and contract as the user typed or navigated between short and long suggestions. Using a shared fixed `400.0` DIP inner width, standard theme row height (`button_row_height(ui)`) and spacing (`ui.spacing().item_spacing.y`), and exact `show_rows` stride alignment keeps both LaTeX suggestion popups readable and free of line-wrapping, row-5 clipping, row-6 peeking, or horizontal jitter.

### Decision 3: Session-scoped anchor locking and viewport-resize re-clamping
Each caret-anchored popup stores a small locked placement state cleared on dismiss/reopen:

- **Canvas `\command` (`commands::Input`)**:
  - Add `popup_anchor: Option<Pos2>` (always `Align2::LEFT_TOP`, initialized on the first draw of `draw_command_popup` using the canvas-viewport-clipped `visible_caret: Rect` passed from `painting.rs`, and discarded automatically when `self.command_input = None`).
  - Update `draw_command_popup(&mut self, ui: &mut egui::Ui, caret: Rect)` (updating the few unit test call sites that currently pass a `Pos2`).
  - Compute `max_inner_height` from the actual style metrics: command textbox frame height (`text_style_height(Monospace).max(interact_size.y) + 10.0` inner margin + spacing) + outer `item_spacing.y` + 5-row `latex_popup_list_max_height(button_row_height(ui), ui.spacing().item_spacing.y)` + outer `item_spacing.y` + hint line height (`text_style_height(Body)`), and compute `textbox_center_offset = popup_frame.total_margin().top + textbox_frame_height * 0.5`.
  - Compute `width` from `LATEX_POPUP_WIDTH` (`400.0` DIP, clamped to narrow viewports) before anchor calculation and pass it into `caret_canvas_command_position` and `clamp_locked_placement`.
  - On each frame, re-clamp `locked_pos` only if the viewport shrunk such that `locked_pos` falls outside `[bounds.left(), (bounds.right() - width - margin.x).max(bounds.left())]` or `[bounds.top(), (bounds.bottom() - max_height).max(bounds.top())]`.
- **`LaTeX source` completion (`SourceCompletionState`)**:
  - Record full active-row bounds via `text_edit_caret_rect` clipped to the `latex-scroll` viewport.
  - Add `locked_placement: Option<(Pos2, Align2)>` and `locked_token_start: Option<usize>`.
  - Clear both in `SourceCompletionState::dismiss()`.
  - Lock `(anchor, pivot)` on the first draw after opening using `latex_popup_list_max_height(button_row_height(ui), ui.spacing().item_spacing.y) + hint_height` (never `candidates.len() * row_stride`).
  - Preserve `locked_placement` while `token.start_byte` stays unchanged (typing `\f` -> `\fr` -> `\fra`, backspacing, etc.). Refresh only if the user moves directly onto a different `\token` start without dismissing, or re-clamp the coordinates to `bounds` (preserving `pivot`) if the viewport shrinks on window resize.
  - When rendering, convert `locked_placement` (`LEFT_BOTTOM` or `LEFT_TOP`) into an exact `Align2::LEFT_TOP` coordinate using the current frame's exact `list_height` (`5`-row viewport when `> 5`, or exact row sum when `<= 5`) plus single-line truncated hint height and popup margin (`exact_top_left_for_anchor`), and pre-seed `AreaState` (`exact_size_area`) so rows are visible immediately on Frame 0 and every shrink/grow transition (`>5 -> <=5`, `4 -> 1`, `1 -> 4`) with zero sizing-pass frame or 1-frame vertical jump.
- **Pinned formulas (`Pins`)**:
  - Add `locked_placement: Option<(Pos2, Align2)>`, cleared in `dismiss_pin_navigation()` and when transitioning `!self.pins.open -> true` in `open_pins()` (NOT cleared during removal confirmation, so returning from confirmation keeps the exact anchor).
  - For `Placement::Canvas`, record the `formula-scroll`-clipped `visible_caret` and compute `(anchor, pivot)` once via `caret_canvas_pin_position` (`caret_popup_position` when `height <= 44.0` DIP; `caret_mid_popup_position` when `> 44.0` DIP) using `picker_caret`, initial `width`, and the exact inner picker height (`header + PICKER_LIST_HEIGHT + hint`), then store in `locked_placement`.
  - For `Placement::Source`, record the `latex-scroll`-clipped full-row `source_caret` via `text_edit_caret_rect` and compute `(anchor, pivot)` once via `caret_popup_position`.
  - On subsequent frames, reuse `locked_placement`, re-clamping only `anchor` within the current viewport bounds (preserving `pivot`) if the window resizes or if a newly rendered preview exceeds the remaining width to the right.
  - Keep `Placement::Footer` reading `self.pins.anchor` with `Align2::RIGHT_BOTTOM` so it stays glued to the footer pin button's right edge even when the window resizes.
  - When rendering `Pins`, convert `(anchor, pivot)` (`LEFT_BOTTOM`, `RIGHT_BOTTOM`, or `LEFT_TOP`) into an exact `Align2::LEFT_TOP` coordinate (`exact_top_left_for_anchor`) with `exact_size_area` using the current frame's exact outer width and deterministic height so reopening with a different width or toggling normal/replacement mode renders with zero 1-frame snap or invisible sizing pass.

### Decision 4: Helper clamp function that preserves locked direction
Introduce a pure helper `clamp_locked_placement(anchor: Pos2, pivot: Align2, bounds: Rect, width: f32, max_height: f32, margin: Vec2, ppp: f32) -> Pos2`:
- Clamps `x` to `[bounds.left(), (bounds.right() - width - margin.x).max(bounds.left())]` for `LEFT_*` pivots.
- For `LEFT_TOP`: clamps `y` to `[bounds.top(), (bounds.bottom() - max_height).max(bounds.top())]`.
- For `LEFT_BOTTOM`: clamps `y` to `[(bounds.top() + max_height).min(bounds.bottom()), bounds.bottom()]`.
- Never changes `pivot`, so viewport resizes keep the popup visible without flipping its locked direction.

## Risks / Trade-offs

- **Empty gap below a short Canvas `\command` popup when opened near the bottom of the window** → Accepted trade-off explicitly aligned with keeping the command textbox completely immovable across list edits and `Esc`.
- **Signature change on `App::draw_command_popup`** → Internal `pub(in crate::app)` method only; update call site in `painting.rs` and the 6 test call sites in `commands_cases.rs` and `menu_navigation/tests.rs`.
- **High DPI and fractional scaling** → Keep `.round_to_pixels(ui.ctx().pixels_per_point())` on both initial lock and resize re-clamp so coordinates remain device-pixel-aligned.
