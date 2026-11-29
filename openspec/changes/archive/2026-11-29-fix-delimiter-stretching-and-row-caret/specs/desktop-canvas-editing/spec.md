# Spec Delta

## ADDED Requirements

### Requirement: Baseline row continuity across navigation, trailing canvas clicks, and mid-token splits
When editing inside a non-fence row container (such as the body row after a summation template or an internal `<mrow>`), exiting a child structure with `ArrowRight`/`ArrowLeft`, clicking empty canvas space to the right of the trailing expression, and splitting a multi-character token in the middle SHALL keep the caret and inserted tokens within that active baseline row rather than jumping out to `<math>` or creating hidden `<mrow>` wrappers.

#### Scenario: Exiting a subscript inside a sum body row stays in the body row
- **WHEN** the user inserts a summation template with a trailing body slot (such as `\sum\limits_{#?}^{#?} #?`), types `f(x_n` inside that body slot, presses `ArrowRight` to exit the subscript `x_n`, and types `)`
- **THEN** the caret lands immediately after `x_n` in the body row alongside `(` so `)` is inserted as a sibling of `(` rather than jumping to `<math>`

#### Scenario: Clicking empty canvas space to the right of a non-fence row stays in that row
- **WHEN** the equation ends inside a non-fence `<mrow>` container (not a closed `is_fence_mrow`) and the user clicks empty canvas space to the right of the formula
- **THEN** the caret is placed at the trailing offset of that deepest trailing non-fence row rather than jumping out to `<math>`, whereas clicking to the right of a closed explicit fence (`\left(...\right)`) places the caret after the fence in its parent row

#### Scenario: Splitting a token in the middle inside a row does not wrap in a nested `<mrow>`
- **WHEN** the caret is in the interior of a multi-character token (such as between `f` and `x` in `<mi>fx</mi>`) whose direct parent is already a row container (`math`, `mrow`, `mtd`, `msqrt`) and the user inserts `(`
- **THEN** the split prefix, inserted node, and suffix are spliced directly into the parent row without introducing an enclosing `<mrow>` wrapper

#### Scenario: Deleting a template structure from an empty slot prunes its orphan trailing placeholder
- **WHEN** the user inserts a multi-part operator template with a trailing body placeholder (such as `\sum\nolimits_{#?}^{#?} #?`), places the caret inside an empty limit slot, and presses `Backspace` twice to select and delete the operator structure while the trailing body placeholder is still empty
- **THEN** the orphaned empty `<mrow>` wrapper and trailing placeholder are pruned cleanly from the parent row instead of leaving an empty dashed placeholder box with the caret sitting outside to its left
