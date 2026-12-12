# Proposal

## Why

Clicking palette templates or custom shortcuts (such as `\widehat{#?}`, `\overline{#?}`, `\vec{#?}`, `\boxed{#?}`, `\prescript`, `^{#?}`, or `\overset{#?}{#?}`) and committing standalone LaTeX template commands (`\widehat`, `\boxed`, `\vec`, etc.) currently steals the single token before the caret even when nothing is selected, because `attaches_to_previous` and `Editor::insert_template` automatically wrap preceding characters on `Scripts`, `Embellishments`, `Bars`, and `Boxes`. Conversely, when the user explicitly selects an expression and inserts a `Sums`, `BigOperators`, or `Integrals` template (such as `\sum\limits_{#?}^{#?} #?` or `\int\limits_{#?}^{#?} #?`), the editor currently places the selection into the lower limit instead of the trailing right-hand operand placeholder.

## What Changes

- Stop auto-attaching to the preceding character when inserting templates via palette buttons, custom shortcuts, or the canvas `\command` popup with no active selection; insert full empty `#?` placeholders instead, and wrap content only when the user explicitly has an active selection.
- Keep direct inline canvas keyboard shorthands (`^`, `_`, `/`) attaching to the preceding expression when typed directly on the Equation Canvas (`x^2`, `x_i`, `\sin^2`, `a/b`).
- When an active selection is wrapped by a `Sums`, `BigOperators`, or `Integrals` template that has a trailing operand `#?` placeholder (such as `\sum\limits_{#?}^{#?} #?`, `\prod\nolimits_{#?}^{#?} #?`, or `\int\limits_{#?}^{#?} #?`), place the selected expression into that trailing right-hand operand slot and leave limit slots empty (moving the caret to the first empty limit slot).
- Keep `\lim_{#? \to #?}`, `\min_{#?}`, and `\max_{#?}` placing any active selection into their lower limit slot (since they have no trailing operand placeholder), and keep slot-free symbols (including bare `\int`, `\sum`, `\prod`, `\alpha`, `+`) replacing any active selection.

## Capabilities

### New Capabilities

<!-- None -->

### Modified Capabilities

- `desktop-canvas-editing`: Require palette, shortcut, and command template insertions without an active selection to keep all placeholders empty (while preserving inline `^`, `_`, `/` shorthands), and route active selections into the trailing operand slot of `Sums`/`BigOperators`/`Integrals` templates while keeping `\lim`/`\min`/`\max` in their lower limit and slot-free symbols replacing selection.
- `desktop-latex-typing`: Clarify that committing standalone template commands (such as `\widehat`, `\boxed`, `\vec`, `\overset`) without an active selection inserts empty placeholder boxes rather than absorbing the preceding canvas token.

## Impact

- `crates/eqntide/src/catalog/templates.rs` (`attaches_to_previous` / inline shorthand helper and catalog unit tests)
- `crates/eqntide-editor/src/structures.rs` (`Editor::insert_template` and selection slot placement for big-operator trailing operand slots)
- `apps/desktop/src/app/palette_ui.rs`, `apps/desktop/src/app/keyboard/completion.rs`, and `apps/desktop/src/app/keyboard/mod.rs` (palette/shortcut/command insertion vs direct `^`, `_`, `/` inline shorthands)
- `crates/eqntide-editor/src/tests/editing_cases.rs` and `apps/desktop/src/app/tests/` (editor and desktop canvas tests)
