# Spec Delta

## MODIFIED Requirements

### Requirement: Equation canvas dispatch and tooltip-only shortcut hints
While the **Equation canvas** has focus, pressing an active palette shortcut SHALL insert its template and update `Recent`, while `LaTeX source` editing stays unaffected; editor action and palette buttons SHALL omit shortcut text or badges from button faces and display shortcuts only in hover tooltips.

#### Scenario: Customizing a shortcut updates Equation canvas insertion and palette tooltip
- **WHEN** the user rebinds `Fraction` from `Ctrl+F` to `Ctrl+Shift+F` and opens the Editor tab
- **THEN** the `Fraction` palette button face displays only its icon without shortcut text, hovering `Fraction` shows `Ctrl+Shift+F` in its tooltip instead of `Ctrl+F`, pressing `Ctrl+Shift+F` on the focused Equation canvas inserts `\frac{#?}{#?}` and records it in `Recent`, and pressing `Ctrl+F` no longer inserts a fraction

#### Scenario: Save button omits shortcut from its label and shows Ctrl+S on hover
- **WHEN** the editor footer renders the Save button in standalone or Office session mode
- **THEN** the primary button label reads `"Save PNG"`, `"Save EMF"`, or `"Save MathML"` (in standalone mode) or `"Save & Return to Document"` (in Office session mode) without `"(Ctrl+S)"` on the button face, and hovering over the primary Save button displays a tooltip containing `Ctrl+S`

#### Scenario: Typing in LaTeX source does not trigger customizable palette template shortcuts
- **WHEN** keyboard focus is inside the **LaTeX source** text box and the user presses a customized palette shortcut
- **THEN** the Equation canvas palette shortcut handler does not intercept or mutate the canvas state out from under the LaTeX text box
