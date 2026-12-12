# Design

## Context

See `proposal.md` for motivation. Currently `apps/desktop/src/app/events.rs` (`inject_placeholders`) converts every empty slot into `<mi data-eqntide-placeholder="true">□</mi>` (`PLACEHOLDER_ATTR = "data-eqntide-placeholder"`), and `crates/eqntide/src/render/layout/row.rs` treats `'□'` (`U+25A1`) as an ordinary math symbol (`Face::Symbol` -> `0.932 em` wide, `0.678 em` ascent, `0.162 em` descent). Desktop rendering then clears `U+25A1` pixels via `clear_placeholder_alpha` and draws the dashed outline (`paint_placeholder` with `rect.shrink(1.0)`) and 76%-height caret (`placeholder_caret_rect`) using that oversized `HitRegion`.

## Goals / Non-Goals

**Goals:**
- Give interactive placeholders an exact uppercase cap-height square visual footprint (`0.66 em × 0.66 em`, `desc = 0.0`) flush on the baseline, with `0.04 em` horizontal sidebearings (`w = 0.74 em`) matching `STIXTwoText` uppercase glyph bearings so neighboring fences, accents, fractions, radicals, and limits fit cleanly.
- Keep desktop `paint_placeholder` and `placeholder_caret_rect` (`76%` height) 1:1 square, cap-height aligned, and crisp at every zoom (`150%..=400%`) and DPI.
- Leave user-typed literal `<mi>□</mi>` (`U+25A1` without `PLACEHOLDER_ATTR`) and non-interactive exports completely unchanged.

**Non-Goals:**
- Redesigning placeholder color tokens, corner-radius cap (`2px`), or caret containment ratio (`76%`).
- Changing vertical bounds of `<mrow>` or non-empty text tokens.

## Decisions

1. **Share `PLACEHOLDER_ATTR` and handle it inside `crates/eqntide/src/render/layout/row.rs`**
   - Define `pub const PLACEHOLDER_ATTR: &str = "data-eqntide-placeholder";` in `eqntide::render` (reused by `apps/desktop/src/app/events.rs` and `apps/desktop/src/app/mod.rs`).
   - Inside `Layout::atoms_mi` (which handles both `Layout::row` and single-leaf `Layout::node` via `"mi"` dispatch), check `kid.attr(PLACEHOLDER_ATTR).is_some()` first and push an `Atom` (`Class::Ord`) with `LBox { hits: Vec::new(), w: (cap_em + 0.08) * em, asc: cap_em * em, desc: 0.0, items: Vec::new() }`, where `cap_em` matches the active optical size (`0.66` for `ssty = 0`, `0.71` for `ssty = 1`, `0.74` for `ssty = 2`).
   - **Rationale:** All empty slots injected by `inject_placeholders`—root `<math/>`, `<mrow/>`, `<mtd/>`, `<msqrt/>`, and empty tokens—normalize to `<mi data-eqntide-placeholder="true">`, so handling it in `atoms_mi` covers every template (`\widehat`, `\frac`, `\sqrt`, `x^{□}`, `□|_{□}^{□}`, matrices, etc.) uniformly in one place and automatically matches `STIXTwoMath` uppercase cap height across Display/Text (`0.66 em`), `Script` (`0.71 * 0.70 em`), and `ScriptScript` (`0.74 * 0.55 em`).
   - **Alternative rejected:** Adjusting only `paint_placeholder` / `Rendered.placeholders` in `apps/desktop`. That would leave `HitRegion`, `\widehat`, `\overline`, `\sqrt`, and `\frac` width stuck at `0.932 em` with `0.162 em` bottom padding.

2. **Exact `ssty`-matched cap height (`0.66 / 0.71 / 0.74 em`), `desc = 0.0`, `0.04 em` horizontal bearings**
   - In `STIXTwoMath-Regular.ttf` / `STIXTwoText-Regular.ttf`, capitals sit on `baseline = 0` at `0.657..0.662 em` (`ssty = 0`), `0.703..0.709 em` (`ssty = 1` script alternates), and `0.731..0.738 em` (`ssty = 2` scriptscript alternates), with ~`0.036 em` horizontal sidebearings. Using `0.66 / 0.71 / 0.74 em` cap height + `0.04 em` bearings prevents `(` / `⟨` fences from touching the square's corners while keeping the visible painted square strictly `cap × cap` at every script level.

3. **Flush cap-height, corner-symmetric dashed box painting (`apps/desktop/src/app/canvas/painting.rs`)**
   - Strip horizontal bearings (`((rect.width() - side) * 0.5)`) and shrink by half-stroke (`stroke_w * 0.5`) on all four edges (`stroke_w = (side * 0.055).clamp(0.85, 1.5)`), so the outer painted stroke edge spans the exact `0.66 em × 0.66 em` square flush from cap height down to the baseline instead of shrinking `13%` inward above the baseline.
   - Scale corner radius `(inner_side * 0.11).clamp(0.8, 2.0)` and per-side dash cadence (`1`, `2`, or `3` cycles centered around the four rounded corner midpoints) proportionally to box size, and align `placeholder_caret_rect` in `apps/desktop/src/app/canvas/geometry.rs` inside the inner square (`square_left + inner_inset`).
   - **Rationale:** Shrinking vertically inward by `6.5%` per side made `□` noticeably shorter than `H`/`B` in `□|_{□}^{□}` vs `H|_{B}^{B}`, whereas half-stroke inset preserves exact cap height and baseline alignment while keeping `LineSegment` output crisp across `150%..=400%` zoom and `ScriptScript` levels.

4. **Empty `items` vector instead of rendering `U+25A1`**
   - Emitting `items: Vec::new()` avoids rasterizing `U+25A1` altogether and keeps `ink_bounds` independent of any `U+25A1` descent (`-0.162 em`). `clear_placeholder_alpha` in `apps/desktop` can remain as a safe no-op guard.

## Risks / Trade-offs

- **Empty `<math/>` overall canvas padding**: `render_interactive_alpha_scaled` enforces `asc >= 0.70 * em` and `desc >= 0.22 * em`, so an isolated `<math/>` placeholder still has `0.70 em` above and `0.22 em` below baseline, avoiding edge clipping of the dashed border at baseline.
- **Very small script placeholders (`ScriptScript`)**: At `12 pt`, `zoom = 1.0`, `ScriptScript` (`0.50x`), `0.65 * em ≈ 3.9 pt` (`~5.2 px`), which remains large enough for `paint_placeholder` (`rect.shrink(1.0)`) and `placeholder_caret_rect` (`height > 0`). Existing tests at `zoom = 1.5, 2.0, 4.0` verify containment across nested `<mroot>`, `<msubsup>`, and `<mfrac>`.
