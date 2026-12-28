# Spec Delta

## ADDED Requirements

### Requirement: Cross-surface completion key-handling and reserved-pin parity
The Equation canvas command popup and the `LaTeX source` box SHALL share identical completion key-interception and reserved-prefix behavior: both surfaces SHALL consume both press and release events for `Ctrl+Space` without inserting a space character, and both surfaces SHALL suppress catalog completion suggestions for `\pin` and reserved pin recall prefixes (`\pin0` through `\pin9`).

#### Scenario: Ctrl+Space release never leaks a trailing space on Equation canvas or LaTeX source
- **WHEN** the user presses and releases `Ctrl+Space` while the caret is on a `\token` in either the Equation canvas command popup or the `LaTeX source` box
- **THEN** suggestions open for the active token and neither the press nor the release inserts a literal space character into the text buffer

#### Scenario: Reserved pin recall prefixes suppress suggestions on both surfaces
- **WHEN** the user types `\pin` or `\pin1` on either the Equation canvas command buffer or the `LaTeX source` box
- **THEN** catalog command suggestions do not open for the reserved pin prefix on either surface while ordinary commands starting with `\pi` (such as `\pi`) continue to suggest normally
