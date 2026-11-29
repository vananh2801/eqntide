# Design

## Context

See `proposal.md` for motivation. Two independent behaviors interact to make `)` appear stretched to `∑` height and make MathML tree structure depend unpredictably on typing/click paths:

1. **Layout (`src/render/layout/`)**: `Layout::atoms_mo` inspects `kid.attr("form")` to assign `FenceRole` (`Prefix`, `Postfix`, `Neutral`), ignoring `kid.attr("stretchy")`. `stretch_delims` then stretches all `delim: Some(_)` atoms — including matched plain `(...)`, `stretchy="false"` MTEF tokens, and unmatched `FenceRole::Neutral` closing/opening delimiters (`&atoms[..i]` / `&atoms[i+1..]`).
2. **Editor & Canvas (`crates/eqntide-editor/`, `desktop/src/app/canvas.rs`)**:
   - `StopEntry::preference` scores `StopKind::Row` as `(1, -(self.depth as isize))`, preferring `<math>` (`depth = 0`) over any enclosing `<mrow>` (`depth >= 1`) whenever multiple row edges share a stop group (for example immediately after exiting `<msub>` at the end of a `<mrow>` body slot).
   - `App::hit_test_caret` falls back unconditionally to `Caret { node: root.id, offset: root.children.len() }` when clicking outside every region's 1pt margin.
   - `Editor::splice` handles `0 < offset < char_len` inside a token by mutating the token into `<mrow>prefix, inserted, suffix</mrow>` even when the token's parent is already a row (`is_row()`).

## Goals / Non-Goals

**Goals:**
- Align layout stretching with explicit fence semantics (`\left...\right` / `stretchy="true"` / `form="prefix"|"postfix"`), keeping plain `(...)` and `stretchy="false"` delimiters at natural size while preserving lone `{` / `}` next to `<mtable>`.
- Ensure `ArrowRight` / `ArrowLeft`, trailing canvas clicks, and mid-token edits preserve row continuity inside non-fence `<mrow>` containers without breaking existing fence-exit or fraction navigation.

**Non-Goals:**
- Changing OMML `<m:d>` or MTEF fence encoding semantics outside the renderer/editor scope.
- Automatically migrating or normalizing legacy `<mrow>` wrappers in existing saved files on load.

## Decisions

### 1. Explicit stretchability gating on `Atom` (`src/render/layout/`)
- Add a `stretchy: bool` (or `Option<bool>` / `StretchPolicy`) field to `Atom` populated in `Layout::atoms_mo` from `kid.attr("stretchy")` and `kid.attr("form")`:
  - `stretchy="false"` -> never stretches (not even as an unmatched delimiter; table-adjacent lone `{`/`}` check can still inspect `delim` if `stretchy != Some("false")`, matching `src/omml/encode/tests.rs` where `<mtable><mo stretchy="false">}</mo>` is OMML-specific or verify whether renderer tests expect `{`/`}` without `stretchy`). Specifically:
    - Explicit stretchy fence: `stretchy == Some("true") || matches!(form, Some("prefix" | "postfix"))`.
    - Table-adjacent `{` / `}` exception: keep `atoms[i]` eligible for the `is_table` check in `fence.rs` when `stretchy != Some("false")` and `delim` is `{` or `}` (covering `<mo>{</mo><mtable>...</mtable>`).
    - All other neutral delimiters without `stretchy="true"` and without `form="prefix" | "postfix"` do not enter `stretch_delims` pairing/unmatched stretching (`delim: None` or gated in `stretch_delims` — keeping `Class::Open` / `Class::Close` intact so TeX spacing around `(` and `)` stays unchanged!).
  - In `stretch_pair`, compare `(asc, desc)` directly against the delimiter's natural glyph reach (`nat_asc + 0.04 * em` and `nat_desc + 0.04 * em`) rather than a flat `asc + desc > 1.25 * em` cutoff. When both sides exceed natural bounds (fractions, big-op limits, matrices), center symmetrically around `axis_height`; when only one side exceeds (such as `\left|\overrightarrow{AB}\right|` or `\left(x^2\right)`), stretch to `(asc.max(nat_asc), desc.max(nat_desc))` so the opposite side stays at natural reach without empty overhang below the baseline.
- **Rationale / Alternative**: Keeping `Class::Open` / `Class::Close` from `class_of(ch)` while disabling stretching preserves TeX horizontal spacing (e.g. `\lim_{...} f(x)` and `\sin(x)` tests in `row.rs`). Alternative (treating plain `(...)` as stretchy when matched and only disabling unmatched neutral stretch) was rejected per Direction A: plain `(...)` should visually differ from `\left(...\right)`.

### 2. Row depth preference in `canonical_stops` (`crates/eqntide-editor/src/stops.rs`)
- Distinguish structural/fence boundaries from transparent `<mrow>` wrappers:
  - Currently `StopKind::Row => (1, -(self.depth as isize))` was written so exiting a fence `<mrow>` (whose trailing delimiter `<mo form="postfix">)</mo>` has `FenceDelimiter` priority `0`) or exiting a nested `<mrow>` at the end of an equation lands in `<math>` (`depth = 0`).
  - Wait: inside a fence `<mrow>`, the closing `</mo>` is a child of the fence `<mrow>`, so the group *after* `</mo>` contains `{ fence_mrow, offset: len }` (`depth = d`) AND `{ parent_row, offset: idx + 1 }` (`depth = d - 1`). We want `ArrowRight` past `)` to land in `parent_row` (`depth = d - 1`), NOT stay inside `fence_mrow`!
  - Conversely, inside a **plain (non-fence) `<mrow>`** (such as `<mrow><munderover>...</munderover><mrow>f(x_n</mrow></mrow>`), when exiting `<msub>` (`x_n`), there is no closing fence; the stop group after `<msub>` contains `{ inner_mrow, offset: len }` (`depth = 2`), `{ outer_mrow, offset: 2 }` (`depth = 1`), and `{ math, offset: 1 }` (`depth = 0`). Staying in `inner_mrow` (`depth = 2`) keeps `)` alongside `(`.
  - Therefore: give `is_fence_mrow(self)` rows lower preference (or `-(depth)` / skip post-fence end stop) than non-fence rows, while non-fence rows prefer **deeper** `depth` (`(1, self.depth as isize)` or a dedicated `StopKind::PlainRow` vs `StopKind::FenceRow` / excluding the end of a closed `is_fence_mrow` when followed by its parent row).
  - Double-check `crates/eqntide-editor/src/tests.rs#L685-L765`:
    - `nested <math><mrow><mrow><mi>x</mi></mrow></mrow></math>` has `TokenStart` (2) and `TokenRest` (4) which both outrank `Row` (1), so it still has 2 stops.
    - `fence` `<mrow><mo prefix>(</mo><mrow><mi>x</mi></mrow><mo postfix>)</mo></mrow>` still exits to `root` after `)` if `is_fence_mrow` does not trap the post-`)` stop inside `fence_mrow`!

### 3. Trailing empty-canvas click resolution (`desktop/src/app/canvas.rs`)
- In `hit_test_caret`, when `matched` is `None` (clicked outside all regions, e.g. to the right of the formula):
  - Instead of always returning `Caret { node: root.id, offset: root.children.len() }`, descend from `root` through trailing children while the trailing child is a non-fence `is_row()` (`tag == "mrow"`, not `is_fence_mrow`, and not `msqrt`), landing at `(deepest_row.id, deepest_row.children.len())` (or trailing edge of its last token? Landing at `(deepest_row.id, deepest_row.children.len())` keeps `splice` / `insert_text` inside that row without accidentally merging into a `<mo>` unless `insert_text` expects token boundary).
  - Wait: if the trailing child is an `is_fence_mrow` (e.g. `\left( ... \right)`), stop at the parent row after it so clicking to the right of `\left(...\right)` stays outside the fence.
  - Also check clicks above/below the formula vs to the left (`point.x < first_region.x`): if `point.x` is to the left of the equation, consider if existing tests expect `offset = root.children.len()` or `0`; keep the descent behavior specifically for trailing empty clicks (or check existing click tests in `canvas_input_tests.rs`).

### 4. Flattened mid-token splitting inside rows (`crates/eqntide-editor/src/editing.rs`)
- In `Editor::splice`: when `caret.node` is a token with `0 < caret.offset < char_len`, check its parent via `self.path(caret.node)`.
- If the parent is a row (`parent.is_row()`, i.e. `math`, `mrow`, `mtd`, `msqrt`), replace `parent.children[child_idx]` in-place with `[prefix?, ...nodes, suffix?]` and place the caret at `(parent_id, child_idx + prefix_count + nodes.len())` (before evaluating placeholder focus).
- Only convert the token into a new `<mrow>` when its parent is NOT a row (e.g. `<mfrac>`, `<msup>`, `<msub>`, `<mroot>`, `<munder>`, `<mover>`, `<munderover>`).
- Check `insert_structure_splits_token_without_losing_style` (`crates/eqntide-editor/src/tests.rs#L49-L69`): that test splits `<mi>ab</mi>` whose direct parent is `<math>` (`is_row()`). Updating `splice` changes `m.children` from `[<mrow><mi>a</mi><msqrt/><mi>b</mi></mrow>]` to `[<mi>a</mi>, <msqrt/>, <mi>b</mi>]` — that test will need updating to assert the flattened row children (or test fixed-arity parent separately for the `<mrow>` fallback), so verify this explicitly in `tasks.md`.

## Risks / Trade-offs

- **Existing token-split test expectation**: `insert_structure_splits_token_without_losing_style` in `crates/eqntide-editor/src/tests.rs` currently asserts `m.children[0].children` after splitting `<mi>ab</mi>` directly under `<math>`. Updating it to assert flattened `<math>` children + adding a fixed-arity parent (`<mfrac>`) test preserves coverage for both cases.
- **OMML/MTEF roundtrip parity on plain `(...)`**: Verify `cargo test --workspace --all-targets --locked` and `export_verification` visual sheets to confirm no existing math-box-layout or roundtrip assertions break when plain `(...)` remains unstretched.
- **Fence exit vs plain-row retention in `stops.rs`**: Using `is_fence_mrow` to distinguish explicit fences from plain `<mrow>` wrappers ensures `ArrowRight` exits `\left(...\right)` in one step past `\right)` while staying inside plain `<mrow>` body slots after exiting `x_n`.

### 5. `\left` completion & balanced `\left`/`\right` validation (`src/catalog/mod.rs`, `desktop/src/commands.rs`, `desktop/src/app/keyboard.rs`)
- Expose all 36 `\left...` fence template commands in `catalog::COMMANDS` with paired fences first (`left( \right)`, `left[ \right]`, etc.).
- Keep `Input::is_command_prefix()` true for `left...` prefixes while `suggestions(&input.name)` is non-empty, while gating space suppression strictly on `Input::is_alphabetic_prefix()` so custom expressions like `\left\langle x \right\rangle` can still type spaces and fall back to raw LaTeX parsing once the prefix diverges from template names.
- Wrap candidate rows in a bounded `ScrollArea` (`max_height(220.0)`) when `candidates.len() > 8` so all `\left` fence choices remain reachable via scroll and arrow keys.
- Validate `\left`, `\right`, and `\middle` delimiter tokens and per-brace pairing depth in `validate_desktop_latex` so both `LaTeX source` and the canvas command popup emit unified `Invalid LaTeX command...` diagnostics before parsing.
