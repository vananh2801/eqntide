# Proposal

## Why

Equation Canvas users experience erratic caret jumps and mispositioned carets—most visibly after saving and re-editing an equation (e.g., `\dfrac{1}{2}` places the caret floating at numerator height to the right of the fraction bar), and across accents, labeled arrows, evaluation bars, OMML functions (`\sin x`), single-sided fences, roots, and pointer clicks on structural gaps. These bugs stem from missing `HitRegion` coverage for unwrapped/decorative nodes, lossy fallback baseline merging, non-canonical carets accepted from pointer/vertical navigation, and visual-order / font-size mismatches between layout, editor stops, and canvas caret geometry.

## What Changes

- **Layout hit-region completeness (`eqntide`)**:
  - Mark unwrapped top-level `<mrow>` in `layout_math` (and other unmarked layout rows/eval bases where applicable) so every editable row node carries an exact `HitRegion` with its own baseline.
  - Ensure whitespace-only `<mtext>` tokens retain non-zero line height (`asc`/`desc`) and full `char_count + 1` caret stops.
- **Canonical navigation stops and visual traversal order (`eqntide-editor`)**:
  - Skip non-editable decorative or invisible `<mo>` nodes in stop collection: accent/bar/brace operators in `mover`/`munder`/`munderover`, procedural arrow operators in labeled arrows, evaluation bar `|` operators in `msub`/`msup`/`msubsup`, and invisible function application `\u{2061}` emitted by OMML decoding.
  - Traverse `<mroot>` in visual left-to-right order (degree index before radicand) and `<mmultiscripts>` in visual left-to-right order (prescripts before base before postscripts), matching rendered order and `is_caret_at_or_before`.
  - Canonicalize initial/explicit caret placement so carets never linger on non-row structural containers, fence delimiters, or non-canonical root wrappers (e.g., empty `<math><mrow/></math>`).
- **Canvas caret geometry, hit-testing, vertical navigation, and placeholders (`eqntide-desktop`)**:
  - Fix `hit_region` fallback merging so it never inherits a deeply nested child's shifted baseline (e.g., a fraction numerator's baseline) for an enclosing row.
  - Fix `caret_rect` fallback when `children.get(caret.offset)` has no `HitRegion` (e.g., empty fence delimiters in `\left\{...\right.` or invisible `\u{2061}`), resolving X from neighboring visible siblings instead of snapping to the row's left edge.
  - Canonicalize `hit_test_caret` results: reject/redirect clicks on structural containers (`mfrac`, `mtable`, `mroot`, `msup`, `msub`, `msubsup`, `menclose`, `mstyle`, `mspace`) and `FenceDelimiter` tokens to the nearest valid editable stop, and map clicks outside the equation's left margin to the leading caret rather than unconditionally jumping to the trailing caret.
  - Improve `move_caret_vertically` and `enter_subtree` to anchor X on the active caret coordinate (instead of node midpoint), pick the nearest token offset on fallback, avoid `FenceDelimiter` targets, and respect vertical proximity in nested structures.
  - Align `caret_font_pt` with `MathContext` scaling rules (full-size `Display`/`Text` fractions, `ScriptScript` `mroot` index, `mmultiscripts` scripts), inject dashed placeholders for empty `<msqrt>`, and refine `selection_caret_x` exemptions for script/table structures.
  - Add comprehensive automated invariant tests verifying that every canonical stop across all supported MathML structures and OMML/MTEF round-trips resolves to a valid `HitRegion` and accurately positioned caret.

## Capabilities

### New Capabilities

### Modified Capabilities
- `math-box-layout`: Require exact `HitRegion` emission (with accurate baseline and glyph-caret stops) for unwrapped top-level `<mrow>` wrappers and whitespace-only `<mtext>` tokens.
- `desktop-canvas-editing`: Extend caret navigation, hit-testing, vertical movement, placeholder, and caret geometry requirements to cover visual-order traversal (`<mroot>`, `<mmultiscripts>`), skipping decorative/invisible `<mo>` operators, canonical caret placement from pointer/vertical actions, accurate baseline and font-size alignment (including post-round-trip wrapped equations), and left/right canvas margin click behavior.

## Impact

- **`eqntide` (`src/render/layout/`)**: `mod.rs` (`layout_math`), `row.rs` (whitespace-only `mtext`), `script.rs` (eval-bar hit marking), and layout tests.
- **`eqntide-editor` (`crates/eqntide-editor/src/`)**: `stops.rs`, `navigation.rs`, `node.rs`, `editing.rs`, and editor unit tests.
- **`eqntide-desktop` (`desktop/src/app/`)**: `canvas.rs`, `events.rs` (`inject_placeholders`), and `tests/canvas_input_tests.rs`.
- No external API breaking changes (`HitRegion` fields and existing public signatures remain backward compatible).
