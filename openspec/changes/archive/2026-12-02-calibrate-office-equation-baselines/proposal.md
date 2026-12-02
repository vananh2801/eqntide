# Proposal

## Why

Inline font continuity passes user testing. At the start of this investigation Word imported renderer depth while WPS added `0.045 × equation size` and used different rounding paths. The user subsequently authorized the common Word half-point formula and preservation of its XML position in WPS. Measurements must distinguish renderer padding, image scale, host normalization and actual alignment error, while retaining the earlier policy comparisons as historical evidence.

The same DOCX need not produce pixel-identical output in Word and WPS. Compatibility needs separate checks for correct stored data and bounded visual differences. The user-approved project limits for vertical cross-host differences are a maximum of 0.5pt and a median of 0.25pt; these are project acceptance criteria, not a Word/WPS standard or proof of an absolute mathematical baseline. Multi-row structures that always span at least two rows—specifically matrices and systems of equations (such as `\begin{aligned}`)—are excluded from inline baseline calibration, MathType baseline parity, and cross-host display tolerance gating because identical vertical placement across Word, WPS, and MathType is not required for them.

## Independent Implementation Boundary

EqnTide will independently model compatible baseline placement from measured outputs of user-provided MathType-created DOCX/PDF samples and publicly documented format parameters. MathType is an output reference, not an implementation source. This change does not obtain, extract, copy, translate, or use MathType source code, template macro code, decompiled binaries, or internal algorithms to implement the baseline model.

## What Changes

- Provide an opt-in baseline diagnostic corpus, extraction tools, and a measurement report for Word and WPS Writer inline MathType OLE equations.
- Capture source font context, equation size, renderer depth, image frame and displayed dimensions, effective run position, host/platform versions, and measurement provenance in explicit units.
- Extract physical geometry from EMF headers and WMF placeable headers, preserving raw units and unknown dimensions when a physical mapping is unavailable.
- Accept user-provided original MathType DOCX samples with optional host-exported PDF and recorded application/font settings as read-only reference data.
- Compare in-scope EqnTide-generated inline equations with native MathType reference rows when available, including a shared baseline marker inside each equation, while excluding multi-row matrices and `\begin{aligned}` systems of equations.
- Measure Word and WPS separately, including WPS direct batch import versus interactive insertion, scaling, and save/reopen behavior.
- Assess case-matched in-scope Word/WPS output against the project display tolerances without requiring pixel identity, gating multi-row matrices or `\begin{aligned}` systems of equations, or relaxing stored DOCX correctness and content/formatting checks.
- Produce an evidence-based recommendation for the baseline formula and host rounding policy, explicitly identifying missing data. Diagnostic collection does not itself change production behavior; the separately user-authorized common position policy is recorded as context, not as a fitted correction.

## Capabilities

### New Capabilities

- `office-equation-baseline-diagnostics`: Reproducible baseline measurement, reference comparison, and reporting for inline Office OLE equations.

### Modified Capabilities

None. Existing insertion, layout, and text continuation contracts remain in force.

## Impact

Future work adds developer-only measurement tooling, fixtures/manifests, and instructions under the existing scripts/tests organization, with opt-in renderer measurement export if existing APIs do not expose enough geometry. Primary read points are `src/render/emf.rs`, `src/docx/ole_xml.rs`, Flat OPC output, and both Writer add-ins. No default rendering behavior, bridge protocol, installation behavior, or presentation add-in changes are planned. Native MathType/Word reference collection requires user-run host steps; absence of those hosts must remain visible in results.
