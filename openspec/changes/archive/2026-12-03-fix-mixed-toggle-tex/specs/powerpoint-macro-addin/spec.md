# Spec Delta

## ADDED Requirements

### Requirement: PowerPoint Toggle LaTeX safely skips native OMML in mixed selections
When a user invokes Toggle LaTeX in Microsoft PowerPoint on a selection containing unsupported native OMML equations alongside EqnTide picture equations or delimited LaTeX, the add-in SHALL leave native OMML equations untouched without aborting or discarding queued conversions for supported targets.

#### Scenario: Mixed selection of EqnTide MathType pictures and native OMML converts all MathType pictures
- **WHEN** a user selects both EqnTide MathType picture shapes and one or more textboxes containing native OMML MathZones in PowerPoint and invokes Toggle LaTeX
- **THEN** all selected EqnTide MathType picture shapes convert to delimited LaTeX textboxes and any queued snippet batches flush normally
- **AND** the native OMML textboxes remain intact without raising an error or aborting the macro

#### Scenario: Selection containing only native OMML reports non-fatal informational guidance
- **WHEN** a user selects only native OMML equations (shapes or text cursor inside a MathZone) without supported MathType pictures or delimited LaTeX and invokes Toggle LaTeX
- **THEN** the add-in leaves the slide unchanged, displays an informational message noting that native OMML is unsupported in PowerPoint, and does not report a client error to the bridge
