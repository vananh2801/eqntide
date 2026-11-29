## MODIFIED Requirements

### Requirement: Preservation of actionable errors, warnings, and major outcomes
Streamlining idle and routine messages SHALL preserve `LaTeX error: ...` diagnostics, compatibility `Warning: ...` banners for the active output target, active progress states (`"Updating equation…"`, `"Returning the result to Office…"`), blocking save/matrix validation messages, operational I/O or bridge errors, and final outcomes (`"Saved."`, `"Batch finished."`, `"Batch stopped."`), while keeping the accent-colored bridge readiness dot unchanged and suppressing cross-target OMML warnings when `MathType` is the active target.

#### Scenario: Actionable errors and compatibility warnings remain visible until resolved
- **WHEN** an invalid LaTeX input, unsupported construct for the active output target (`OMML` when `OMML` is active, or `MathType` when `MathType` is active), blocked save attempt, or session/bridge failure occurs
- **THEN** the status bar continues to display the corresponding error, warning, or blocking reason according to the existing priority order

#### Scenario: MathType target suppresses OMML-only compatibility warnings
- **WHEN** `MathType` is the active output target and the equation is supported by MathType but contains a construct not supported in OMML
- **THEN** the status bar does not display an OMML compatibility warning such as `"Warning: ... is not supported in OMML (MathType target active)."`
