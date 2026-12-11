# Proposal

## Why

Big-operator, sum, and integral templates from the desktop palette insert a trailing empty `<mrow/>` operand slot alongside the operator limit structure (`<mrow><munderover>...</munderover><mrow/></mrow>`). While pressing `Backspace` or `Delete` inside a limit slot follows two-step selection-first deletion of the big-operator construct, pressing `Backspace` or `Delete` inside the empty trailing operand slot currently does nothing at root level (or mistakenly selects an outer enclosing structure such as a parent `<mfrac>`), because `enclosing_structure` only inspects ancestors rather than the preceding big-operator sibling.

Auditing the rest of `eqntide-editor` against this same two-step empty-slot deletion contract reveals four closely related gaps:
1. When a big operator and its trailing empty `<mrow/>` sit directly as siblings inside a multi-child row (rather than a dedicated two-child wrapper `<mrow>`), `cleanup_after_row_removal` does not prune the trailing `<mrow/>` if only the big-operator node is selected and removed (affecting deletion from both the trailing slot and limit slots).
2. Transparent `<mstyle>`/`<mpadded>` style wrappers produced by MTEF decoding (`tmSUM`, `tmPROD`, `tmCOPROD`, `tmUNION`, `tmINTER`, `tmINTEG`, `tmSUMOP`, `tmINTOP`) and `\textstyle`/`\displaystyle` are not treated as row-like containers during selection erasure or cleanup, leaving stray `<mrow/>` or `<mstyle/>` shells behind, and `\biguplus`/`\bigsqcup` are missing from big-operator recognition.
3. `<mmultiscripts>` (used by all `\prescript` templates in `Scripts` and `Embellishments`) is missing from `is_structure_tag`, so pressing `Backspace` or `Delete` in any empty prescript or base slot fails to select the `<mmultiscripts>` construct.
4. The evaluation bar template (`\left. #? \right|_{#?}^{#?}`) parses as `<msubsup><mrow><mo .../><mrow/><mo ...>|</mo></mrow><mrow/><mrow/></msubsup>`, so:
   - pressing `Backspace` or `Delete` in its empty base slot stops at the inner `is_fence_mrow` instead of the enclosing `<msubsup>`, and the second press clears the base slot and destroys the vertical bar;
   - `Editor::insert_template` treats any `<msubsup>` as taking the preceding expression even when `children[0]` is a fence `<mrow>` rather than an empty `<mrow/>` base, causing `\left. #? \right|_{#?}^{#?}` after `f(x)=` to steal `=`;
   - deleting all typed content inside fence slots (`\left. #? \right|_{#?}^{#?}`, `\left( #? \right)`, `\left\langle #? \middle| #? \right\rangle`) or three-child binary template slots (`{#?}/{#?}`, `\lim_{#? \to #?}`) lets `cleanup_after_row_removal` / `prune_empty_token` erase the `<mrow/>` placeholder (or retain an empty token inside fixed-arity parents like `\frac{x}{2}`), removing the visible `□` box.

## What Changes

- Extend two-step selection-first deletion in `eqntide-editor` so pressing `Backspace` or `Delete` inside an empty trailing operand `<mrow/>` immediately following a big-operator node (including nested empty `<mrow>` wrappers and `<mstyle>`/`<mpadded>` containers) selects the big-operator construct on the first press and deletes it on the second press as one undoable step.
- When the empty trailing operand `<mrow/>` and its preceding big-operator node form a two-child template wrapper (`<mrow>` or `<mstyle>`), select that wrapper on the first press; when they sit as adjacent siblings inside a larger row, select the contiguous two-node span covering both the big-operator node and its trailing empty `<mrow/>` (both from the trailing slot and from empty limit slots of that big operator) so `erase_selection()` removes both together without leaving an orphan `□` or touching neighboring expressions.
- Support transparent `<mstyle>`/`<mpadded>` wrappers in `deletion.rs` and `editing.rs` (`erase_selection`, `remove_node_and_place_caret`, `cleanup_after_row_removal`, and big-operator unwrapping) and include `\biguplus` (`⨄`) and `\bigsqcup` (`⨆`) in big-operator detection.
- Prevent deletion from an empty big-operator trailing operand slot from climbing past the big-operator wrapper to select an unrelated outer ancestor structure (such as an enclosing `<mfrac>` or `<msqrt>`).
- Add `"mmultiscripts"` to `is_structure_tag` in `crates/eqntide-editor/src/node.rs` so empty slots of `\prescript` templates follow two-step selection-first deletion.
- Skip inner evaluation-bar base fence wrappers (`is_fenced_eval_bar_base` whose parent is `<msub>`/`<msup>`/`<msubsup>`) in `enclosing_structure` and empty-fence deletion (`delete_from_row_caret`) so pressing `Backspace` or `Delete` in the empty base of `\left. #? \right|_{#?}^{#?}` selects and deletes the entire `<msubsup>` evaluation bar rather than corrupting its base, and guard `Editor::insert_template` so `<msubsup>` only captures the preceding token when `children[0]` is an empty `<mrow/>` base.
- Preserve and restore `<mrow/>` placeholders when deleting content back to empty inside fence segments (all `\left...\right...`, `\left\langle #? \middle| #? \right\rangle`, `\left. #? \right|_{#?}^{#?}`), three-child binary template rows (`{#?}/{#?}`, `\lim_{#? \to #?}`), big-operator trailing slots, and direct token children of fixed-arity containers (`\frac{x}{2}`).

## Capabilities

### New Capabilities

<!-- None -->

### Modified Capabilities

- `desktop-canvas-editing`: Extend the two-step selection-first deletion requirement to cover empty trailing operand slots of big-operator templates (`Sums`, `BigOperators`, `Integrals`, including multi-child row siblings and `<mstyle>` wrappers), `<mmultiscripts>` (`\prescript`) empty slots, and evaluation-bar (`\left. #? \right|_{#?}^{#?}`) empty base slots for both `Backspace` and `Delete`.

## Impact

- `crates/eqntide-editor/src/node.rs` (`is_structure_tag` adding `"mmultiscripts"`, plus any shared wrapper helpers)
- `crates/eqntide-editor/src/deletion.rs` (`handle_empty_slot_delete`, `enclosing_structure`, `delete_from_row_caret`, `remove_node_and_place_caret`, big-operator sibling/limit-slot span selection, and eval-bar fence skipping)
- `crates/eqntide-editor/src/editing.rs` (`erase_selection` and `cleanup_after_row_removal` handling transparent `<mstyle>`/`<mpadded>` row wrappers)
- `crates/eqntide-editor/src/tests/editing_cases.rs` (unit tests covering big-op trailing placeholders, multi-child row siblings, `<mstyle>` wrappers, `\prescript`/`mmultiscripts`, and `\left. #? \right|_{#?}^{#?}`)
- `apps/desktop` Equation Canvas behavior via `eqntide-editor` (no UI layout or catalog changes required)
