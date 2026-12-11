# Design

## Context

`App::caret_rect` in `apps/desktop/src/app/canvas/geometry.rs` currently handles three vertical-sizing branches:
1. Empty placeholders (`placeholder_region(caret.node)`): centered 76% inside the dashed box.
2. Decorative embellishment bases (`active_embellishment_base()`): 88% of `base_region.height`, clamped against over/under accents.
3. All other positions: ignores `HitRegion::y` / `height` and computes a single-line band from `placeholder_metrics::measure_placeholder`.

Meanwhile, `App::selection_rect` in the same file already computes the exact vertical band for any node region using:
`top = region.y.min(region.baseline - 0.72 * em_pt)`
`bottom = (region.y + region.height).max(region.baseline + 0.22 * em_pt)`

In `eqntide-editor`, a caret adjacent to a token inside a row (e.g., after `x` in `x + \dfrac{1}{2x}`) has `caret.node` pointing to `<mi>x</mi>` (`offset: 1`), while `Editor::splice` inserts subsequent input into the enclosing row (`<math>` / `<mrow>` / `<mtd>` / `<msqrt>`). Conversely, a single-token slot directly inside a fixed-arity container (e.g., `<mn>2</mn>` inside `<mfrac><mn>1</mn><mn>2</mn></mfrac>`) is promoted to its own `<mrow>` on edit, so the token itself is the active insertion region.

## Goals / Non-Goals

**Goals:**
- Unify non-placeholder caret vertical bounds with `selection_rect` around a shared vertical-band helper.
- Resolve the active insertion region for any caret position so tokens inside a row inherit that enclosing row's vertical band, while direct slots of fixed-arity structures retain their local band.
- Keep `<msqrt>` internal carets bounded to the radicand children (excluding the radical sign/overbar) and keep decorative accent-base carets bounded to 100% of the base content band (excluding the accent/bar/brace).

**Non-Goals:**
- Changing empty placeholder (`□`) 76% caret containment.
- Modifying horizontal caret resolution (`resolve_caret_x`, `selection_caret_x`) or `eqntide-editor` canonical stops / splice behavior.
- Changing layout `HitRegion` generation in `crates/eqntide`.

## Decisions

### 1. Resolve active insertion region from `caret.node`
- **Decision**: Compute the caret's target vertical band via a helper `caret_vertical_band(&self, caret_node_id: u64) -> Option<(f32, f32)>`:
  - Walk up from `caret_node_id` through transparent wrapper tags (`mstyle`, `mpadded`, `mphantom`) if any.
  - If the resolved node is a token (`is_token()`) whose nearest non-wrapper parent is a row (`is_row()`), use that parent row as the active region; otherwise use the resolved node itself (handles fixed-arity single-token slots like `<mfrac><mn>1</mn><mn>2</mn></mfrac>`, `<mover><mi>x</mi><mo>^</mo></mover>`, or `<msup><mi>x</mi><mn>2</mn></msup>`).
  - If the active region is `<msqrt>` (with non-empty children), compute the union vertical band of its children's `HitRegion`s (matching `selection_rect` over `0..children.len()`), excluding `<msqrt>`'s radical overbar/hook.
  - Otherwise, compute the vertical band directly from `hit_region(region_id)` using `em_pt = self.caret_font_pt(region_id)`.
- **Rationale**: Matches `Editor::splice`'s exact insertion target and requires no changes to `eqntide-editor` or layout hit-region emission.
- **Alternative considered**: Emitting an extra inner `HitRegion` from `crates/eqntide` specifically for `<msqrt>` radicand content. Rejected because computing the child union in `geometry.rs` reuses the exact same `HitRegion`s that `selection_rect` already uses and avoids touching the layout engine.

### 2. Unify selection and caret vertical bounds on ink-fitted `region_vertical_band`
- **Decision**: Extract one shared helper `region_vertical_band(&self, node_id: u64, region: &HitRegion) -> (f32, f32)` computing `[region.y.min(baseline - 0.45 * em_pt), (region.y + region.height).max(baseline)]`, and use it in both `selection_rect` and `caret_rect`.
- **Rationale**: Guarantees `selection_rect` and `caret_rect` stay identical across all structures. Removing the `0.72 / 0.22` line-height padding eliminates the empty overhang beneath flat glyphs (`2` in `\dfrac{1}{2}`, `1x` in `\sqrt{1x}`, `Abc` in `\widehat{Abc}`), while clamping ascent to `0.45 * em_pt` and bottom to `baseline` keeps thin operators like `-` clearly visible above the baseline without hanging downward.

### 3. Remove `placeholder_metrics.rs` and `88%` accent-base special case
- **Decision**:
  - Remove the `88%` `active_embellishment_base` special case in `caret_rect` (and check whether `active_embellishment_base` / `clamp_vertical_to_embellishment` / `placeholder_metrics.rs` have any remaining callers so no dead code remains).
  - Inside an accent/bar/brace base (`\hat{x}` or `\widehat{Abc}`), the enclosing container `<mover>`/`<munder>`/`<munderover>` is not a row, so step 1 naturally stops at the base (`<mi>x</mi>` or `<mrow>Abc</mrow>`) and uses 100% of its vertical band, excluding the decoration.
- **Alternative considered**: Keeping `clamp_vertical_to_embellishment` as a safety clamp on top of the 100% band. Note that `selection_rect` does not clamp to embellishments and already clears the decoration cleanly; if any short base under a low accent ever touches `over_region`, clamping could clip the caret shorter than `selection_rect`, so matching `selection_rect` directly is preferred.

### 4. Text mode (`<mtext>`)
- **Decision**: Remove the special `(0.85 * em_pt, 0.20 * em_pt)` height override for `is_caret_in_text()` in `caret_rect`; `<mtext>` keeps its `pal.text_caret` color while its vertical band comes from step 1 (its enclosing row when inside a row such as `math`, or `<mtext>` itself if standalone).

## Risks / Trade-offs

- [Unwrapped `<msqrt>` child layout with missing child `HitRegion`] -> Fall back to `hit_region(msqrt.id)` if no child yields a `HitRegion`.
- [Short glyph under a tight over-accent (e.g., `\hat{x}`) using `baseline - 0.72 * em_pt`] -> In `selection_rect` this same band is already used; verify visually/in tests that `\hat{x}` and `\widehat{Abc}` remain legible and consistent with selection highlights.
- [Existing unit tests in `caret_cases.rs`, `accent_caret_cases.rs`, and `placeholder_caret_cases.rs` assert the old placeholder-height and 88% accent-height rules] -> Update those test expectations to assert active-region parity with `selection_rect`.
