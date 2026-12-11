# Spec Delta

## MODIFIED Requirements

### Requirement: Selection-first Backspace and Delete in empty structural slots
When the caret is inside an empty editable slot of a non-table structure (`mfrac`, `mroot`, `msqrt`, `msub`, `msup`, `msubsup`, `munder`, `mover`, `munderover`, `mmultiscripts`, `menclose`, or a fenced expression, including the empty base of an evaluation bar `\left. #? \right|_{#?}^{#?}`) with no active selection or command buffer, pressing `Backspace` or `Delete` SHALL select the enclosing structure on the first press, and pressing `Backspace` or `Delete` again SHALL delete the selected structure as a single undoable edit.

#### Scenario: Backspace in an empty fraction denominator selects then deletes the fraction
- **WHEN** the equation contains `\frac{1}{□}` with the caret inside the empty denominator and the user presses `Backspace`
- **THEN** the first `Backspace` selects the entire `\frac{1}{□}` structure, and a second `Backspace` removes the fraction completely (undoable in one step)

#### Scenario: Delete in an empty structural slot selects then deletes the structure
- **WHEN** the caret is inside an empty slot of `x^{□}`, `\sqrt{□}`, `\prescript{□}{}{□}`, or `(□)` and the user presses `Delete`
- **THEN** the first `Delete` selects the entire enclosing structure, and a second `Delete` removes it

#### Scenario: Backspace in an empty evaluation-bar base selects then deletes the evaluation bar
- **WHEN** the caret is inside the empty base slot of `\left. #? \right|_{#?}^{#?}` and the user presses `Backspace` or `Delete`
- **THEN** the first press selects the entire `<msubsup>` evaluation-bar structure rather than only the inner base fence `<mrow>`, and the second press deletes it completely as a single undoable edit

#### Scenario: Backspace in a nested empty slot selects the immediate enclosing structure
- **WHEN** the equation contains `1 + \frac{2}{□}` or `\sqrt{\frac{1}{□}}` and the caret is in the empty denominator `□`
- **THEN** pressing `Backspace` selects the inner `\frac` rather than deleting the outer expression

#### Scenario: Deleting content inside fence, evaluation-bar, fraction, or limit slots preserves empty placeholders
- **WHEN** the user types content inside an evaluation bar (`\left. #? \right|_{#?}^{#?}`), fence (`\left( #? \right)`, `\left\langle #? \middle| #? \right\rangle`), inline fraction (`{#?}/{#?}`), `\lim_{#? \to #?}`, or loaded `\frac{x}{2}` / `\left. x \right|_{0}^{1}` and deletes all content inside that slot back to empty
- **THEN** the editor retains or restores an empty `<mrow/>` placeholder in that slot with the caret inside it so the dashed `□` box remains visible and two-step selection-first deletion continues to work

## ADDED Requirements

### Requirement: Selection-first Backspace and Delete in empty big-operator operand slots
When the caret sits inside an empty trailing operand slot immediately following a big-operator, sum, or integral structure (with no active selection or command buffer), pressing `Backspace` or `Delete` SHALL select the enclosing big-operator construct and its trailing slot on the first press, and pressing `Backspace` or `Delete` again SHALL remove both as a single undoable edit.

#### Scenario: Backspace in an empty trailing operand slot at root selects then deletes the big operator
- **WHEN** the user inserts a big-operator template (such as `\sum\limits_{#?}^{#?} #?`, `\prod\nolimits_{#?}^{#?} #?`, `\bigsqcup\limits_{#?}^{#?} #?`, or `\int\limits_{#?}^{#?} #?`), places the caret inside the empty trailing operand placeholder `□`, and presses `Backspace`
- **THEN** the first `Backspace` selects the entire big-operator template (including the operator, any limits, and the trailing placeholder), and a second `Backspace` deletes it completely as a single undoable edit

#### Scenario: Delete in an empty trailing operand slot selects then deletes the big operator
- **WHEN** the caret sits inside the empty trailing operand placeholder `□` of a big-operator template and the user presses `Delete`
- **THEN** the first `Delete` selects the big-operator construct, and a second `Delete` removes it cleanly without leaving a stray empty placeholder

#### Scenario: Sibling big operator and trailing empty slot in a multi-child row or style wrapper delete together
- **WHEN** a big-operator node and its empty trailing operand `<mrow/>` sit directly as siblings in a multi-child row (such as `<math><mi>a</mi><mo>+</mo><munderover>...</munderover><mrow/></math>`) or inside a transparent `<mstyle>` wrapper (such as from MTEF import or `\textstyle`) and the user presses `Backspace` or `Delete` twice from either the trailing slot or an empty limit slot
- **THEN** the first press selects both the big operator and its trailing empty placeholder together without touching neighboring expressions, and the second press deletes both cleanly without leaving a stray empty placeholder or `<mstyle>` shell

#### Scenario: Backspace inside a nested big operator selects the big operator rather than the outer structure
- **WHEN** a big-operator template with an empty trailing operand placeholder is nested inside another structure (such as `\frac{\sum\limits_{#?}^{#?} #?}{2}`) and the user presses `Backspace` or `Delete` inside the empty trailing placeholder
- **THEN** the first press selects the inner big-operator construct rather than selecting the outer `\frac` structure

#### Scenario: Deleting a big-operator operand back to empty restores two-step deletion
- **WHEN** the user types an operand inside the trailing placeholder of a big-operator template, deletes all characters of that operand so the slot becomes empty again, and then presses `Backspace` or `Delete`
- **THEN** the first press selects the big-operator construct and the second press deletes it cleanly
