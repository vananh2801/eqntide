# Design

## Context

See `proposal.md` for motivation. Currently:

- `crates/eqntide/src/catalog/templates.rs` exposes `attaches_to_previous(source)`, returning `true` for all `Scripts`, `Embellishments`, `Bars`, and `Boxes` templates as well as script prefixes and decoration command prefixes.
- `apps/desktop/src/app/palette_ui.rs` (`App::insert_template`, used by palette clicks, custom shortcuts, and `^`/`_` canvas keys) and `apps/desktop/src/app/keyboard/completion.rs` (`App::commit_command_input`) branch on `attaches_to_previous(source)` to call `Editor::insert_template_wrapping_previous`.
- `crates/eqntide-editor/src/structures.rs` (`Editor::insert_template`) independently sets `takes_previous_base = true` for `msup`/`msub`/`msubsup` nodes with an empty `<mrow/>` base (`^{#?}`, `_{#?}`, `_{#?}^{#?}`, `{#?}'`), so even calling `Editor::insert_template` directly steals the preceding token when nothing is selected.
- `fill_first_empty_slot` in `crates/eqntide-editor/src/structures.rs` performs depth-first traversal for the first empty `<mrow>`/`<mtd>` slot, which hits the lower limit of `<mrow>[big_op_with_limits, empty_mrow]</mrow>` instead of the trailing right-hand operand `<mrow/>`.

## Goals / Non-Goals

**Goals:**
- Ensure palette buttons, custom shortcuts, and `\command` completions insert templates with empty placeholders whenever there is no active selection, wrapping only an active selection.
- Preserve direct inline canvas keyboard shorthands (`^`, `_`, `/`) attaching to the preceding expression in `App::handle_canvas_text`.
- Route active selections into the trailing operand `<mrow/>` for `Sums`, `BigOperators`, and `Integrals` templates while keeping `\lim`/`\min`/`\max` routing selections to their lower limit and slot-free symbols replacing the selection.

**Non-Goals:**
- Changing LaTeX parser behavior (`\vec{x}`, `\widehat{x}`, `\int_0^1 x dx`) or `LaTeX source` editing.
- Changing selection-replacement behavior for slot-free symbols (`\int`, `\sum`, `\prod`, `\alpha`, `+`, etc.).

## Decisions

### 1. Decouple explicit template insertion from inline `^`/`_`/`/` shorthands

- In `crates/eqntide-editor/src/structures.rs`, change `Editor::insert_template` so it calls `self.insert_template_impl(template, false)`. It continues to wrap any active selection (`erase_selection()`), and never steals an unselected preceding node.
- Keep `Editor::insert_template_wrapping_previous(&mut self, template)` for inline keyboard shorthands (`^`, `_`, `/` in `apps/desktop/src/app/keyboard/mod.rs`), which explicitly pass `take_previous = true`.
- In `apps/desktop/src/app/palette_ui.rs` (`App::insert_template`) and `apps/desktop/src/app/keyboard/completion.rs` (`App::commit_command_input`), always call `self.editor.insert_template(&template)`.
- In `crates/eqntide/src/catalog/templates.rs`, update or narrow `attaches_to_previous` (keeping or updating `catalog::tests` accordingly: `attaches_to_previous` either returns `true` only for inline `^`/`_`/fraction shorthands or is retired if unused; let's check if any external caller depends on it—`eqntide::catalog::attaches_to_previous` is `pub`, so keeping it accurate for inline script/fraction shorthands or updating its doc and callers avoids unnecessary API churn).
- **Alternative considered:** Removing `insert_template_wrapping_previous` completely so even `^`, `_`, `/` stop attaching. Rejected by the user (Option A) because typing `x^2`, `x_i`, `\sin^2`, and `a/b` inline is standard keyboard shorthand.

### 2. Route active selections into trailing operand slots for big-operator templates

- In `crates/eqntide-editor/src/structures.rs`, extend template slot selection (`fill_selection_slot`) used by `insert_template_impl`:
  - Detect the big-operator wrapper shape `<mrow>[big_op, empty_mrow]</mrow>` where `children.len() == 2`, `children[0]` is a big-operator script/limit node (`msub`, `msup`, `msubsup`, `munder`, `mover`, `munderover`, or bare big-op `<mo>`) whose base `<mo>` matches `is_big_op` / `is_integral` (or `\u{2231}`, `\u{2A03}`..=`\u{2A06}`, matching `deletion.rs` and `omml::encode::nary`), and `children[1]` is an empty non-fence `<mrow/>`.
  - When that shape matches, fill `children[1]` (the trailing right-hand operand `<mrow/>`) with `selected` instead of descending into `children[0]`'s limit slots.
  - Because `splice` (`editing.rs:668-678`) moves the caret to the first remaining empty placeholder inside the inserted node, the caret automatically focuses the lower limit `□` after wrapping `f(x)` on the right.
  - Templates without a trailing `<mrow/>` (such as `\lim_{#? \to #?}`, `\min_{#?}`, `\max_{#?}`—whose base is `<mi>`/`<mo>` text `"lim"`, `"min"`, `"max"`, and which have `<munder>` directly with no trailing sibling `<mrow/>`) fall through to `fill_first_empty_slot`, placing `selected` into the lower limit as requested.
  - Slot-free symbols (`\int`, `\sum`, `\prod`, etc.) contain no empty `<mrow/>` or `<mtd/>`, so `erase_selection()` + `splice()` replaces the selection directly as before.

## Risks / Trade-offs

- [Existing unit tests expecting `attaches_to_previous(r"\vec{#?}")` or `Editor::insert_template(&msup)` to steal preceding tokens] -> Mitigation: update those tests (`crates/eqntide/src/catalog/tests.rs` and `crates/eqntide-editor/src/tests/editing_cases.rs`) to test `insert_template` empty-placeholder insertion vs `insert_template_wrapping_previous` inline shorthand behavior explicitly.
- [Shared big-operator predicate across `eqntide-editor` modules] -> Mitigation: reuse a single `pub(crate)` helper in `node.rs` (or `deletion.rs`) for `is_big_op_node` rather than duplicating big-operator detection between `deletion.rs` and `structures.rs`.
