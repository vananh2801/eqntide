# Design

## Context

See `proposal.md` for motivation. In `eqntide`, big-operator, sum, and integral palette templates (`\sum\limits_{#?}^{#?} #?`, `\prod\nolimits_{#?}^{#?} #?`, `\int\limits_{#?}^{#?} #?`, etc.) parse into:

- A two-child `<mrow>` wrapper `[big_op, empty_mrow]` when inserted via `catalog::template` (or sibling nodes `[big_op, empty_mrow]` when spliced directly into an existing row, or `[big_op, empty_mrow]` inside `<mstyle displaystyle="true">` / `<mstyle><mrow>...</mrow></mstyle>` when decoded from MTEF `tmSUM`/`tmINTEG` or parsed with `\textstyle`/`\displaystyle`), where `big_op` is `<munderover>`, `<munder>`, `<mover>`, `<msubsup>`, `<msub>`, `<msup>`, or a bare big-operator `<mo>` (possibly wrapped in single-child `<mstyle>`/`<mrow>`/`<mpadded>`).
- In `crates/eqntide-editor/src/deletion.rs`, `delete_from_row_caret` routes any empty row slot (`is_effectively_empty`) to `handle_empty_slot_delete(slot_id, backward)`, which calls `enclosing_structure(slot_id)`. Because `enclosing_structure` only climbs ancestors (`mtable`, `is_structure_tag`, `is_fence_mrow`), an empty trailing `<mrow/>` skips its plain `<mrow>` / `<mstyle>` parent and either returns `None` at `<math>` (no-op) or matches an unrelated outer ancestor like `<mfrac>`.

Additionally, inspecting `node.rs`, `deletion.rs`, and `editing.rs` reveals four directly related empty-slot deletion gaps:
1. `cleanup_after_row_removal` in `crates/eqntide-editor/src/editing.rs` only removes `row_id` when the entire row becomes empty; in a multi-child row (`[..., big_op, empty_mrow, ...]`), removing `big_op` alone leaves `empty_mrow` behind and places the caret inside it.
2. Transparent `<mstyle>`/`<mpadded>` wrappers (emitted by MTEF decode and `\textstyle`/`\displaystyle`) are not treated as row-like variable-arity containers in `erase_selection`, `remove_node_and_place_caret`, and `cleanup_after_row_removal`, so deleting a child inside `<mstyle>` clears it to `<mrow/>` or leaves an empty `<mstyle/>` shell.
3. `"mmultiscripts"` (`\prescript` templates in `Scripts` and `Embellishments`) is absent from `is_structure_tag` in `crates/eqntide-editor/src/node.rs`.
4. Evaluation bar `\left. #? \right|_{#?}^{#?}` parses as `<msubsup><mrow><mo stretchy="true" form="prefix"/><mrow/><mo stretchy="true" form="postfix">|</mo></mrow><mrow/><mrow/></msubsup>`, where:
   - `is_fence_mrow` on the inner base `<mrow>` intercepts `enclosing_structure` and empty-fence deletion (`delete_from_row_caret`) before reaching `<msubsup>`, causing the second press to clear `children[0]` and destroy the vertical bar `|`;
   - `Editor::insert_template` previously captured the preceding token for any `<msubsup>`, stealing `=` when inserting `\left. #? \right|_{#?}^{#?}` after `f(x)=`;
   - `cleanup_after_row_removal` and `prune_empty_token` remove `<mrow/>` (or omit `<mrow/>` when removing direct tokens) inside fence `<mrow>` segments and three-child binary template rows (`{#?}/{#?}`, `\lim_{#? \to #?}`, `\left\langle #? \middle| #? \right\rangle`), erasing the visible `□` placeholder when content is deleted back to empty.

## Goals / Non-Goals

**Goals:**
- Match limit-slot two-step (`Backspace` and `Delete`) selection-first deletion when the caret sits in an empty trailing operand `<mrow/>` immediately after a big operator.
- Handle two-child template wrappers (`<mrow>[big_op, empty_mrow]</mrow>` and `<mstyle>[big_op, empty_mrow]</mstyle>`) as well as adjacent siblings `[..., big_op, empty_mrow, ...]` inside a larger row or nested structure without leaving an orphan `□` behind.
- Preserve existing limit-slot behavior (`deleting_sum_template_from_limit_slot_prunes_trailing_empty_placeholder`), and extend sibling-pair pruning when deleting from a limit slot if `big_op` and `empty_mrow` sit directly inside a multi-child row.
- Handle `<mstyle>`/`<mpadded>` transparent style wrappers cleanly across deletion and selection cleanup, and recognize all supported big-operator symbols (`is_big_op`, `is_integral`, `\u{2231}`, `\u{2A03}`..=`\u{2A06}`).
- Enable two-step selection-first deletion for `<mmultiscripts>` (`\prescript`) empty slots and evaluation-bar (`\left. #? \right|_{#?}^{#?}`) empty base slots.

**Non-Goals:**
- Changing catalog templates (`#?` trailing slot stays) or LaTeX serialization.
- Changing deletion behavior when the trailing operand slot is non-empty (normal character/token deletion and `climb_plain_row_boundary` continue to apply).
- Changing deletion behavior for non-big-operator sibling `<mrow/>` nodes (such as `<math><mi>a</mi><mrow/><mi>b</mi></math>`).

## Decisions

### 1. Recognize preceding big-operator sibling and select the full construct

In `crates/eqntide-editor/src/deletion.rs`, before `enclosing_structure(slot_id)` climbs to outer ancestors inside `handle_empty_slot_delete`, check whether `slot_id` (climbing any nested effectively-empty plain non-fence `<mrow>` wrappers) is an empty non-fence `<mrow>` whose immediately preceding sibling in its parent row-like container (`is_row()` or transparent `mstyle`/`mpadded`/`mphantom`) is a big-operator node:

- **What counts as a big-operator node:**
  - A bare `<mo>` (possibly wrapped in single-child `<mstyle>`/`<mrow>`/`<mpadded>`) whose trimmed single character satisfies `eqntide::symbols::is_big_op(ch) || eqntide::symbols::is_integral(ch)` or matches `'\u{2231}' | '\u{2A03}' | '\u{2A04}' | '\u{2A05}' | '\u{2A06}'` (covering `\biguplus` and `\bigsqcup` from `latex::extensions::native` and all OMML n-ary operators), or
  - A script/limit node (`msub`, `msup`, `msubsup`, `munder`, `mover`, `munderover`, possibly wrapped in single-child `<mstyle>`/`<mrow>`/`<mpadded>`) whose base child (`children.first()`) unwraps to such a big-operator `<mo>` (consistent with `stops.rs` and `omml::encode::nary::as_nary_op`).
- **What gets selected on the first press:**
  - If `slot_id` is the second child of a plain (non-fence) two-child `<mrow>` or `<mstyle>`/`<mpadded>` wrapper `[big_op, empty_mrow]`, select that **wrapper** (or outer single-child `<mstyle>`/`<mpadded>` wrapper if present). Rationale: visually, the selection highlight on canvas covers both the big operator and the empty `□` slot where the caret was resting, and the second `Backspace`/`Delete` removes the entire wrapper in one `erase_selection()` step cleanly.
  - Otherwise (if `big_op` and `empty_mrow` sit as adjacent siblings `[..., big_op, empty_mrow, ...]` inside a multi-child row or `<math>`), select the **contiguous two-child span** `(parent_id, big_op_idx, big_op_idx + 2)` (`anchor = Caret { node: parent_id, offset: big_op_idx }`, `caret = Caret { node: parent_id, offset: big_op_idx + 2 }`). Rationale: `cleanup_after_row_removal` does not remove a trailing `<mrow/>` when earlier/later siblings keep the parent row non-empty; selecting both siblings together highlights both `big_op` and `□` on the first press and removes both in one `erase_selection()` step on the second press without touching neighboring expressions.
  - Apply the same two-sibling span selection when `handle_empty_slot_delete` is triggered from an empty limit slot (`msub`/`msup`/`msubsup`/`munder`/`mover`/`munderover`) of a `big_op` whose immediately following sibling in a multi-child row is an empty non-fence `<mrow/>`, while keeping single-node selection when inside a two-child wrapper `<mrow>` so `deleting_sum_template_from_limit_slot_prunes_trailing_empty_placeholder` stays unchanged.

### 2. Apply symmetrically for both `Backspace` and `Delete`

`handle_empty_slot_delete` handles both `backward == true` (`Backspace`) and `backward == false` (`Delete`) identically for big-operator trailing operand slots, `<mmultiscripts>`, and evaluation-bar base slots, matching the behavior specified in `desktop-canvas-editing`.

### 3. Stop before climbing to outer ancestors

When `slot_id` matches the preceding big-operator check, `handle_empty_slot_delete` selects that target immediately rather than continuing up the ancestor chain. This ensures nested cases such as `\frac{\sum_{#?}^{#?} #?}{2}` select the inner `\sum` construct instead of the outer `\frac`.

### 4. Support transparent style wrappers (`mstyle`, `mpadded`, `mphantom`) in deletion and cleanup

Keep `Node::is_row()` unchanged (`math | mrow | mtd | msqrt`) so `stops.rs` does not emit redundant stops on style wrappers, and introduce a small internal helper (`is_variable_arity_container` or `is_row_or_style_wrapper`) used by `deletion.rs` (`delete`, `remove_node_and_place_caret`, big-op sibling detection) and `editing.rs` (`erase_selection`, `cleanup_after_row_removal`) so `<mstyle>`/`<mpadded>`/`<mphantom>` delete children cleanly instead of clearing them to `<mrow/>` via `clear_as_tag`, and prune empty style wrappers automatically.

### 5. Include `mmultiscripts`, skip evaluation-bar inner fence wrappers, and preserve slot placeholders

- Add `"mmultiscripts"` to `is_structure_tag` in `crates/eqntide-editor/src/node.rs` so empty prescript, postscript, and base slots of `\prescript` templates follow standard two-step selection-first deletion.
- Extract or share `is_fenced_eval_bar_base` (`<mrow>` starting with an empty `<mo>` and ending with `|` / `\u{2223}`, used in `stops.rs`) so when `enclosing_structure` or empty-fence deletion (`delete_from_row_caret`) sees such a fence `<mrow>` whose direct parent is `<msub>`, `<msup>`, or `<msubsup>`, it targets the enclosing script/evaluation-bar container instead of the inner `<mrow>`.
- Guard `Editor::insert_template` in `crates/eqntide-editor/src/structures.rs` so `msup`/`msub`/`msubsup` only attaches to the preceding item when `children[0]` is an empty `<mrow/>` base slot (preventing `\left. #? \right|_{#?}^{#?}` from stealing `=` after `f(x)=`).
- Preserve empty `<mrow/>` placeholders in `cleanup_after_row_removal` via `is_preserved_row_placeholder` (covering big-operator trailing slots, sole children between fence delimiters, and `{#?}/{#?}` / `\lim_{#? \to #?}` / `\left\langle #? \middle| #? \right\rangle` three-child `<mrow>` slots), restore `<mrow/>` when `prune_empty_token` or `cleanup_after_row_removal` empties a fence segment (`is_empty_fence_gap`), and convert emptied direct tokens inside fixed-arity containers (`prune_empty_token`) to `<mrow/>` via `clear_as_tag`.

## Risks / Trade-offs

- [Unrelated adjacent `<mrow/>` after a big operator in a multi-child row] -> Mitigation: require the trailing slot to be an empty non-fence `<mrow>` (`tag == "mrow" && !is_fence_mrow(slot) && is_effectively_empty(slot)`) at child index `idx > 0` immediately preceded by a recognized big-operator node; ordinary tokens or non-empty rows are unaffected.
- [Parent `<mrow>` / `<mstyle>` wrapper collapsing] -> Mitigation: `cleanup_after_row_removal` climbs and removes empty non-fence `<mrow>` and style wrappers (`mstyle`/`mpadded`/`mphantom`), so after deleting a two-child wrapper or two-sibling span, no empty shell remains.
- [Ordinary fenced script base `(□)^2` vs evaluation bar `\left. □ \right|_{#?}^{#?}`] -> Mitigation: only skip `is_fence_mrow` inside `msub`/`msup`/`msubsup` when it matches `is_fenced_eval_bar_base` (empty opening delimiter + closing `|` / `∣`); ordinary visible fences like `(□)^2` retain existing behavior.
