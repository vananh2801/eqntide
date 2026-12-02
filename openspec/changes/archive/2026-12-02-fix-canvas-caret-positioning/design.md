# Design

## Context

See `proposal.md` for motivation and full bug inventory. The desktop Equation Canvas caret pipeline spans three workspace crates:

1. **Layout (`eqntide::render::layout`)**: produces `LBox` trees with `RawHit` entries normalized into `InteractivePreview.regions` (`HitRegion`), each keyed by its MathML child-index path.
2. **Structural Editor (`eqntide-editor`)**: defines canonical caret stops (`Node::stops` in `stops.rs`), horizontal navigation (`navigation.rs`), initial caret placement (`editing.rs`), and structural deletion (`deletion.rs`).
3. **Desktop Canvas (`eqntide-desktop`)**: resolves node regions (`hit_region`), caret bar geometry (`caret_rect`, `caret_font_pt`, `selection_caret_x`), pointer hit-testing (`hit_test_caret`), vertical navigation (`move_caret_vertically`, `enter_subtree`), and empty-slot placeholders (`inject_placeholders`).

Currently there is no enforced cross-layer invariant tying canonical stops, layout `HitRegion`s, and pointer/vertical caret targets together. As a result, layout shortcuts (unwrapping top-level `<mrow>`, procedurally drawing decorative `<mo>`s) silently break caret geometry and navigation.

## Goals / Non-Goals

**Goals:**
- Establish and test a strict cross-layer invariant: **every canonical stop produced by `eqntide-editor` resolves to a valid `HitRegion` with the correct baseline and non-origin screen rectangle**.
- Guarantee that every user interaction (keyboard horizontal/vertical arrows, pointer clicks anywhere on canvas, initial load of OMML/MTEF round-tripped equations) lands exclusively on canonical editable stops.
- Keep `eqntide::render::HitRegion` and existing public APIs backward compatible without changing raster/EMF/SVG visual output (aside from adding empty `<msqrt>` canvas placeholders).

**Non-Goals:**
- Changing OMML/MTEF serialization or visual math typography/layout metrics.
- Making decorative operators (such as accent hats or stretchy arrow glyphs) independently text-editable via caret navigation; users edit or delete the enclosing structure instead.
- Redesigning the multi-line or selection model beyond fixing the caret alignment bugs identified in `proposal.md`.

## Decisions

### 1. Exact `HitRegion` emission for unwrapped top-level `<mrow>` and eval-bar bases, plus baseline-safe `hit_region()` merging
- **Choice**:
  - In `src/render/layout/mod.rs` (`layout_math`), when `[only] if only.tag == "mrow"` is unwrapped, call `layout_box.mark(only)` before returning so path `[0]` receives an exact `HitRegion` at the main equation baseline (`y = 0` in layout space).
  - In `src/render/layout/script.rs`, mark the unwrapped eval-bar base `<mrow>` at baseline `0.0` (spanning `inner` + bar) and mark the bar `<mo>` strictly on the bar glyph/rule width rather than the combined bar+limits box.
  - In `src/render/layout/row.rs`, give whitespace-only `<mtext>` tokens standard font ascent/descent (`0.72 * em`, `0.22 * em` or text font metrics) and emit `char_count + 1` evenly/advance-spaced caret offsets.
  - In `desktop/src/app/canvas.rs` (`hit_region`), harden the fallback merge for any still-unmarked container: instead of keeping the first post-order descendant's baseline (which is the deepest leaf, e.g. a fraction numerator), select the baseline from the **shallowest** matching descendant (minimum `path.len()`)—and when multiple direct children exist, prefer the first child at that minimum depth.
- **Alternative considered**: Removing the `[only] if only.tag == "mrow"` unwrap in `layout_math` and calling `self.node(only, ...)`. Rejected because `layout.row(&only.children, ...)` is relied upon for top-level display spacing; simply marking `layout_box.mark(only)` preserves identical visual layout while guaranteeing exact hit geometry.

### 2. Skip non-editable decorative and invisible `<mo>` operators in `eqntide-editor/src/stops.rs`
- **Choice**: Add targeted structural predicates in `stops.rs` (keeping `node.rs` clean) so `collect_stops` skips:
  - Invisible function application `<mo>\u{2061}</mo>` (and empty zero-width `<mo>` tokens).
  - Decorative accent / over-under bar / over-under brace `<mo>` children inside `mover`, `munder`, `munderover` (matching the exact conditions handled procedurally by `bigop.rs` and `arrow.rs`, including stretchy arrow `<mo>` children in labeled arrows).
  - Evaluation bar `<mo>|</mo>` bases inside `msub`/`msup`/`msubsup` (matching `delimiter::is_eval_bar_base`).
  - Refine `Node::is_fence_delimiter` so it only treats `<mo>` as a fence delimiter when it carries `stretchy="true"` or `form="prefix"|"infix"|"postfix"` **and** is a delimiter token (or inside a fence row), avoiding false positives on arbitrary non-fence MathML operators.
- **Alternative considered**: Emitting synthetic `HitRegion`s for decorative `<mo>`s in `bigop.rs`/`arrow.rs`/`script.rs` and keeping stops on them. Rejected because the user confirmed decorative operators should not be caret stops—stopping on an accent hat or arrow glyph causes confusing extra keypresses and lets typing/Backspace corrupt the template.

### 3. Visual left-to-right stop traversal for `<mroot>` and `<mmultiscripts>`
- **Choice**:
  - In `stops.rs`, handle `<mroot>` explicitly by visiting `children[1]` (degree index) before `children[0]` (radicand), aligning horizontal navigation with rendered visual order and with `canvas.rs::is_caret_at_or_before`.
  - Handle `<mmultiscripts>` explicitly by splitting children at `<mprescripts/>`: traverse prescript pairs (left-to-right), then `children[0]` (base), then postscript pairs (skipping `<none/>` and `<mprescripts/>`). Mirror the same child ordering in `canvas.rs::is_caret_at_or_before` so selection ordering stays consistent.
- **Alternative considered**: Keeping MathML DOM order for `<mroot>`. Rejected by user preference and because `is_caret_at_or_before` already uses visual order, creating a direct contradiction during selection.

### 4. Canonical caret enforcement across editor initialization, pointer hit-testing, and vertical movement
- **Choice**:
  - Add a canonicalization helper on `Editor` (or in `navigation.rs` / `stops.rs`) so:
    - `Editor::new` initializes on the first canonical stop (e.g., `(mrow_id, 0)` for empty `<math><mrow/></math>` instead of `(math_id, 0)`).
    - `hit_test_caret` never returns a caret on a non-row structural container (`mfrac`, `mtable`, `mroot`, `msup`, `msub`, `msubsup`, `menclose`, `mstyle`, `mspace`) or on a `FenceDelimiter` token.
      - When a click hits a `FenceDelimiter`, map left/right half of the opening/closing delimiter to the canonical outside or inside boundary stop of the enclosing fence row.
      - When a click hits a non-row structural container (e.g., fraction bar, matrix gutter, script gap), resolve to the closest canonical stop among that container's descendants (or enclosing row boundaries around it) by `(vertical distance, horizontal distance)`.
      - When a click falls outside all regions (`matched == None`), compare `point.x` against the root equation's horizontal bounds: clicks left of `root_region.x` return the leading canonical stop (`stops.first()`), while clicks at or right of the trailing edge continue to return `trailing_caret_in(root)` (preserving existing baseline row continuity).
      - Tighten region hit-testing tie-breaking so exact containment (`0pt` margin) always wins over the `1pt` tolerance band, preventing deep adjacent structures from stealing clicks inside a shallower sibling token.
- **Alternative considered**: Rejecting non-canonical carets inside `Editor::set_caret` by snapping silently to stop 0. Rejected because snapping to stop 0 is itself a teleport bug; `hit_test_caret` has pointer coordinates to pick the geometrically closest canonical stop, while `Editor::set_caret` can still normalize wrapper boundaries (`math` -> inner empty `mrow`) when needed.

### 5. Zero-hit sibling fallback in `caret_rect`, `MathContext`-aligned `caret_font_pt`, and empty `<msqrt>` placeholders
- **Choice**:
  - In `canvas.rs::caret_rect`, when `node.children.get(caret.offset)` has no `HitRegion`, search backward for the nearest preceding visible sibling (`prev.x + prev.width`) and, if none, forward for the nearest following visible sibling (`next.x`), falling back to `region.x` only when no sibling has a region.
  - Rewrite `canvas.rs::caret_font_pt` as a tiny state machine mirroring `eqntide::render::layout::MathContext` (`Display`, `Text`, `Script`, `ScriptScript`) with STIXTwoMath scale factors (`1.0`, `1.0`, `0.70`, `0.55` matching `script_percent_scale_down` / `script_script_percent_scale_down`):
    - `mfrac`: stays `Text` (`1.0x`) from `Display`/`Text` unless `displaystyle="false"` (`Script`); stays `Script`/`ScriptScript` when already scripted.
    - `msub`/`msup`/`msubsup`/`munder`/`mover`/`munderover` (child >= 1) and `mmultiscripts` scripts (non-base, non-`mprescripts`/`none`): `for_superscript`/`for_subscript` transition.
    - `mroot` (`child_idx == 1`): `ScriptScript`.
    - `msqrt` / `mroot` (`child_idx == 0`): preserves style (cramped only).
    - `mstyle`: updates `Display`/`Text` on `displaystyle` and shifts script level on `scriptlevel` if present.
    - `mtable`: enters `Text` unless already scripted.
  - In `desktop/src/app/events.rs::inject_placeholders`, include empty `msqrt` (when `children.is_empty()`) by injecting a placeholder `<mi>&#x25A1;</mi>` (or `<mrow><mi>...</mi></mrow>` matching how `mfrac`/`mroot` inject empty slot placeholders) so the radical vinculum spans the dashed box and `caret_rect` places the caret inside the box instead of on the `√` hook.
  - In `canvas.rs::selection_caret_x`, broaden the inner-structure exemption to include `msup | msub | msubsup | munder | mover | munderover | mmultiscripts | mtable` alongside `mfrac | mroot | msqrt`.

### 6. Caret-anchored vertical navigation (`move_caret_vertically` and `enter_subtree`)
- **Choice**:
  - Compute the reference `caret_x` from the active caret's actual x coordinate (reusing the same x-resolution logic as `caret_rect`, in equation points) rather than `current.x + current.width / 2.0`.
  - When `move_caret_vertically` enters a target token or falls back across regions, skip `FenceDelimiter` nodes and select the token's character offset closest to `caret_x` (using `region.carets` when available) rather than hardcoding `offset: 0`.
  - In `enter_subtree(node_id, target_x, from_above: Option<bool>)`, when descending into a nested multi-level structure (such as `\frac{a}{\frac{1}{2}}` from above), prefer the child slot vertically closest to the entry direction (topmost slot when moving down, bottommost slot when moving up) before breaking ties by horizontal proximity to `target_x`.

## Risks / Trade-offs

- **[Risk] Skipping decorative `<mo>` in `stops.rs` could accidentally skip a real editable operator if predicate is too broad** -> **Mitigation**: Restrict decorative-operator skipping strictly to exact structural positions matching layout (`mover`/`munder`/`munderover` script child that is an accent/bar/brace or base child that is a stretchy arrow; `msub`/`msup`/`msubsup` base child matching `is_eval_bar_base`; and `\u{2061}` invisible function application). Add unit tests verifying normal operators (`+`, `=`, `\sum`, `\int`, `\lim`, plain `mover` with text/identifier over-script) remain navigable.
- **[Risk] Changing `<mroot>` stop order could break existing tests that assumed DOM order** -> **Mitigation**: Audit and update any existing `eqntide-editor` / `eqntide-desktop` tests for `<mroot>`, and explicitly verify `<mroot>` round-trip navigation (`ArrowRight`, `ArrowLeft`, `Backspace`, `Delete`, `Shift+Arrow`) in tests.
- **[Risk] Injecting a placeholder inside empty `<msqrt>` changes layout path indices if injected as a child vs marked directly** -> **Mitigation**: Follow the exact pattern already used in `events.rs::inject_placeholders` (where placeholder children are mapped back via `path.pop()` or tracked in `placeholders` with the parent `msqrt` path), and test clicking/typing/deleting inside empty `\sqrt{□}`.
- **[Risk] `caret_font_pt` scale constants drifting from font table constants** -> **Mitigation**: Read or mirror STIXTwoMath's exact OpenType `MATH` table percentages (`script_percent_scale_down` / `script_script_percent_scale_down`) via `eqntide::render::font::fonts().constants()` (or expose a small read-only helper if needed) so caret height tracks font metrics automatically.
