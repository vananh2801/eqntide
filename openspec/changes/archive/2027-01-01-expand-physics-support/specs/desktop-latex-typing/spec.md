# Spec Delta

## ADDED Requirements

### Requirement: Physics completions in both equation editors
The LaTeX source box and Equation canvas command buffer SHALL offer the supported physics command forms and aliases with case-sensitive names, correct argument frames and nested completion in unit arguments. Unit-only names SHALL be scoped to unit contexts without hiding existing math commands.

#### Scenario: Fill a quantity
- **WHEN** a user accepts `\qty` for `\qt` in either editor
- **THEN** the editor inserts `\qty{}{}` with focus inside the value slot and Ctrl+Right moves to the unit slot
- **AND** completing `\ki` in the unit slot offers `\kilo` and preserves an already typed value

#### Scenario: Complete an existing derivative
- **WHEN** a user completes the command in `\pdv[2]{f}{x}` or selects an order-bearing derivative template from an empty command
- **THEN** filled arguments remain intact and new empty frames are inserted only once
- **AND** accepting a suggestion in the canvas buffer keeps it editable until the separate commit action

### Requirement: Consistent physics validation and editing
Both equation inputs SHALL apply the same argument and option rules to typed and pasted physics expressions. Invalid drafts SHALL remain editable without changing the committed equation. Valid input SHALL support ordinary undo and redo.

#### Scenario: Recover from a missing unit
- **WHEN** the user enters `\qty{5}{}` in source or tries to commit it on the canvas
- **THEN** both show the same missing-unit diagnostic and preserve the draft while blocking invalid save or commit
- **AND** correcting it to `\qty{5}{\metre}` permits a single insertion with an editable value and unit

#### Scenario: Revise a quantity after insertion
- **WHEN** a user changes the exponent in an acceleration unit and invokes undo and redo
- **THEN** the active editor history restores each value and the other editor displays the corresponding equation without stale source

### Requirement: Source and completion consistency on the canvas
Typed and pasted Equation commands SHALL preserve verified source on insertion, copy, undo and redo. Equation suggestions SHALL include primary forms and their supported input aliases with shipped English, Vietnamese and Russian labels.

#### Scenario: Mixed input follows the usual canvas serialization rules
- **WHEN** the user enters `\mathbf{x^2 + y}+\SI{5}{\meter}+\mathord{,}` in one canvas operation
- **THEN** the source is `\mathbf{x^{2}+y}+\qty{5}{\metre}+{,}`
- **AND** undo and redo operate on the entire insertion

#### Scenario: Insert and edit source on the canvas
- **WHEN** the user inserts `\qty{5}{\metre}` or pastes `\vb{F}=\qty{5}{\newton}` on the canvas
- **THEN** the measurement survives a subsequent unrelated edit and undo, and the vector exports as `\mathbf{F}`

#### Scenario: Complete an alias without changing the draft spelling
- **WHEN** the user requests matches for `\vb`, `\vb*`, `\bm`, `\SI` or `\si` in LaTeX source or the canvas command buffer
- **THEN** the matching alias appears once with its own argument frame and accepting it retains its spelling
- **AND** `\meter` and `\liter` are offered alongside `\metre` and `\litre` only in a unit argument
- **AND** committing or exporting `\SI{5}{\meter}` yields `\qty{5}{\metre}`
