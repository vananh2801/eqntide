# Spec Delta

## ADDED Requirements

### Requirement: Physics vector accents and products
The editor and conversions SHALL support physics `\va` and `\vu` with an optional star, plus `\vdot` and `\cross`. Ordinary `\vec`, `\hat`, `\cdot` and `\times` SHALL keep their existing meanings.

#### Scenario: Vector styling and order
- **WHEN** a user enters `\va{F}\vdot\vu{i}` or `\va*{v}\cross\vu*{\alpha}`
- **THEN** the first operand has an arrow and the second a hat, with bold upright Latin for plain forms and bold italic symbols for starred forms
- **AND** the dot and cross match the bold product signs of physics

### Requirement: Inline derivative notation
Starred `\dv*` and `\pdv*` SHALL use the same argument order and differential symbols as the supported unstarred forms with a slash in place of a stacked fraction.

#### Scenario: Ordinary and mixed orders
- **WHEN** the input is `\dv*[2]{x}{t}+\pdv*{f}{x}{y}`
- **THEN** the result displays d²x/dt² + ∂²f/∂x∂y with upright ordinary differentials and editable powers
- **AND** a following `\dv{x}{t}` still uses a stacked fraction
