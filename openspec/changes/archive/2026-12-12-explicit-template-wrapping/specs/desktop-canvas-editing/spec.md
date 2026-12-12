# Spec Delta

## ADDED Requirements

### Requirement: Selection-only wrapping for palette, shortcut, and command templates
Palette tile clicks, custom shortcut insertions, and committed `\command` templates SHALL insert empty placeholder slots when no selection is active, wrapping an expression only when explicitly selected. Direct inline `^`, `_`, and `/` keystrokes on the Equation Canvas SHALL continue attaching to the preceding expression.

#### Scenario: Clicking accent, bar, box, or script tiles after existing tokens inserts empty placeholders
- **WHEN** the Equation Canvas contains `y=` or `x` with no active selection and the user clicks `\widehat{#?}`, `\overline{#?}`, `\boxed{#?}`, `\prescript{#?}{}{#?}`, or `^{#?}` in the palette (or triggers its custom shortcut)
- **THEN** the editor inserts the template with empty placeholder boxes (`y=\widehat{□}`, `x\widehat{□}`, etc.) without absorbing the preceding token

#### Scenario: Wrapping an explicit selection with an accent, bar, box, or script template
- **WHEN** the user highlights an expression such as `x+1` on the Equation Canvas and clicks `\widehat{#?}`, `\overline{#?}`, `\boxed{#?}`, `\overset{#?}{#?}`, or `^{#?}`
- **THEN** the selected expression becomes the base/primary slot of the inserted template (`\widehat{x+1}`, `\boxed{x+1}`, `(x+1)^{□}` / `{x+1}^{□}`)

#### Scenario: Direct inline ^, _, and / keys continue attaching to the preceding expression
- **WHEN** the user types `x` followed by `^`, `_`, or `/` directly on the Equation Canvas with no active selection
- **THEN** the editor attaches `x` as the base of `x^{□}`, `x_{□}`, or `\frac{x}{□}`

### Requirement: Trailing operand selection wrapping for big-operator and integral templates
When an active selection exists and the user inserts a `Sums`, `BigOperators`, or `Integrals` template that has a trailing right-hand operand placeholder, the editor SHALL place the selection into that trailing operand placeholder and focus the first remaining empty limit placeholder, whereas `\lim`, `\min`, and `\max` SHALL place the selection into their lower limit and slot-free symbols SHALL replace the selection.

#### Scenario: Wrapping a selection with a sum, product, or integral template places it on the right
- **WHEN** the user selects `f(x)` on the Equation Canvas and inserts `\sum\limits_{#?}^{#?} #?`, `\prod\nolimits_{#?}^{#?} #?`, or `\int\limits_{#?}^{#?} #?`
- **THEN** `f(x)` is placed in the trailing right-hand operand slot (`\sum_{□}^{□} f(x)`), the limit slots remain empty, and the caret moves to the lower limit placeholder `□`

#### Scenario: Wrapping a selection with lim, min, or max keeps it in the lower limit
- **WHEN** the user selects `x` and inserts `\lim_{#? \to #?}`, `\min_{#?}`, or `\max_{#?}`
- **THEN** `x` is placed in the lower limit slot (`\lim_{x \to □}`, `\min_{x}`, `\max_{x}`)

#### Scenario: Slot-free integral and operator symbols replace an active selection
- **WHEN** the user selects `x` and clicks a slot-free symbol such as bare `\int`, `\sum`, `\prod`, or `\alpha`
- **THEN** the symbol replaces the selected expression rather than appending the selection to its right
