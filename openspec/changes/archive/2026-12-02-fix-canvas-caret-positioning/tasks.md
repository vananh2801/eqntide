# Tasks

## 1. Layout HitRegion Completeness (`eqntide`)

- [x] 1.1 Mark the unwrapped top-level `<mrow>` in `src/render/layout/mod.rs` (`layout_math`) so path `[0]` receives an exact `HitRegion` at the main equation baseline, and add a unit test in `src/render/mod.rs` verifying `<math><mrow><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow></math>` emits path `[0]` with main baseline rather than numerator baseline
- [x] 1.2 Fix evaluation-bar base hit marking in `src/render/layout/script.rs` (`scripts`) so the unwrapped `<mrow>` base is marked at baseline `0.0` and the bar `<mo>` region reflects only the bar bounds without swallowing limit widths, and verify with a layout unit test for `x|_{0}^{1}`
- [x] 1.3 Fix whitespace-only `<mtext>` layout in `src/render/layout/row.rs` so Unicode/ASCII space-only `<mtext>` gets non-zero line height (`asc`/`desc`) and `char_count + 1` caret x positions, and verify with a layout unit test for `<mtext>\u{2009}</mtext>` and `<mtext>  </mtext>`

## 2. Canonical Stops, Visual Order, and Initialization (`eqntide-editor`)

- [x] 2.1 Skip non-editable decorative and invisible `<mo>` operators in `crates/eqntide-editor/src/stops.rs` (`\u{2061}` invisible function application, empty zero-width `<mo>`, accent/bar/brace `<mo>` in `mover`/`munder`/`munderover`, procedural arrow `<mo>` in labeled arrows, and eval-bar `<mo>|</mo>` in `msub`/`msup`/`msubsup`), refine `Node::is_fence_delimiter` in `crates/eqntide-editor/src/node.rs`, and add unit tests confirming decorative operators are skipped while ordinary operators (`+`, `=`, `\sum`, `\int`, plain `mover`) remain navigable
- [x] 2.2 Implement visual left-to-right stop traversal in `crates/eqntide-editor/src/stops.rs` for `<mroot>` (degree before radicand) and `<mmultiscripts>` (prescripts before base before postscripts, skipping `<mprescripts/>` and `<none/>`), and add/update unit tests in `crates/eqntide-editor/src/tests.rs` verifying `ArrowRight`/`ArrowLeft`/`Backspace`/`Delete` order
- [x] 2.3 Canonicalize initial caret placement in `crates/eqntide-editor/src/editing.rs` (`Editor::new`) and add a canonical-caret normalization/query helper in `crates/eqntide-editor/src/navigation.rs` (e.g., for empty `<math><mrow/></math>` -> `(mrow_id, 0)` and checking canonical stops), verified by unit tests in `crates/eqntide-editor/src/tests.rs`

## 3. Canvas Caret Geometry, Placeholders, and Font Scaling (`eqntide-desktop`)

- [x] 3.1 Harden `hit_region` fallback baseline selection in `desktop/src/app/canvas.rs` to prefer the shallowest matching descendant's baseline (minimum `path.len()`) instead of the first post-order leaf, and add a test in `desktop/src/app/tests/canvas_input_tests.rs` verifying caret baseline after `\dfrac{1}{2}` following OMML and MTEF round-trips
- [x] 3.2 Fix `caret_rect` zero-hit sibling fallback in `desktop/src/app/canvas.rs` so offsets before zero-hit children (empty postfix delimiter in `\left\{x\right.` / `\begin{cases}...\end{cases}`, OMML `\u{2061}`) resolve X from adjacent visible siblings instead of snapping to `region.x`, and verify with canvas unit tests
- [x] 3.3 Align `caret_font_pt` in `desktop/src/app/canvas.rs` with `MathContext` scaling rules (full-size display/text fractions unless `displaystyle="false"`, `ScriptScript` for `<mroot>` degree, script scaling for `<mmultiscripts>`, `mstyle` attributes) and broaden `selection_caret_x` exemptions to `msup`/`msub`/`msubsup`/`munder`/`mover`/`munderover`/`mmultiscripts`/`mtable`, verified by unit tests in `desktop/src/app/tests/canvas_input_tests.rs`
- [x] 3.4 Inject placeholder rendering for empty `<msqrt/>` in `desktop/src/app/events.rs` (`inject_placeholders`) so empty square roots show a dashed box under the vinculum and position the caret inside it, verified by canvas unit tests for deleting inside `\sqrt{x}`

## 4. Pointer Hit-Testing and Caret-Anchored Vertical Navigation (`eqntide-desktop`)

- [x] 4.1 Update `hit_test_caret` in `desktop/src/app/canvas.rs` to prioritize exact containment over the `1pt` tolerance margin, redirect clicks on `FenceDelimiter` tokens to canonical fence boundary stops, redirect clicks on non-row structural containers (`mfrac`, `mtable`, `mroot`, `msup`, `msub`, `msubsup`, `menclose`, `mstyle`, `mspace`) to the nearest canonical editable stop, and map left-margin clicks outside the formula to the leading canonical stop, verified by pointer click tests in `desktop/src/app/tests/canvas_input_tests.rs`
- [x] 4.2 Update `move_caret_vertically` and `enter_subtree` in `desktop/src/app/canvas.rs` (plus `is_caret_at_or_before` for `<mmultiscripts>`) to anchor on the active caret's actual x coordinate, select the nearest valid token offset on fallback, never land on `FenceDelimiter` nodes, and prioritize vertical entry proximity in nested structures (such as `\frac{a}{\frac{1}{2}}`), verified by vertical navigation tests in `desktop/src/app/tests/canvas_input_tests.rs`

## 5. Cross-Layer Invariant Tests and Pre-Commit Verification

- [x] 5.1 Add a comprehensive cross-layer caret invariant test suite in `desktop/src/app/tests/canvas_input_tests.rs` sweeping every canonical stop (direct parse, OMML round-trip, and MTEF round-trip) across fractions, accents (`\hat`, `\vec`, `\overline`, `\underbrace`), labeled arrows (`\xrightarrow`), evaluation bars (`x|_{0}^{1}`), OMML functions (`\sin x`), single-sided fences (`\left\{...\right.`, `\begin{cases}`), `<mroot>`, `<mmultiscripts>`, `<mtable>`, empty `<msqrt>`, and whitespace `<mtext>`, asserting every stop has a valid `HitRegion`, non-origin `caret_rect`, accurate baseline, and valid click/arrow round-trips
- [x] 5.2 Run full workspace verification (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm zero warnings and all tests pass
