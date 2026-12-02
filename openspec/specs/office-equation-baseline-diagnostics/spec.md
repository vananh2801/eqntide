# office-equation-baseline-diagnostics Specification

## Purpose

Provides reproducible measurement and comparison of inline equation baselines and bounded cross-host display compatibility in Word and WPS Writer without silently changing production placement behavior.

## Requirements

### Requirement: Baseline measurements identify geometry and provenance
Diagnostic output SHALL identify each equation, source document, producing engine, insertion path, host/platform version, surrounding text font/size, equation font/size, displayed dimensions, source frame dimensions, scale, renderer depth when known, and effective vertical position. Raw and normalized values SHALL retain units and provenance; unknown values SHALL remain explicitly unavailable.

#### Scenario: Extract a saved EqnTide document
- **WHEN** a saved DOCX and its matching generation manifest are analyzed
- **THEN** the report associates equations with their source rows and records geometry, position, font context, and scale without overwriting the source document

#### Scenario: Inspect a native MathType document without baseline metadata
- **WHEN** a reference DOCX does not expose an authoritative equation baseline depth
- **THEN** the report marks that depth unavailable and retains the measurable placement data
- **AND** it does not treat image ink bounds or a missing position attribute as a known baseline

#### Scenario: Inspect WMF reference geometry
- **WHEN** a DOCX references a WMF preview with a valid placeable header
- **THEN** the diagnostic preserves its bounding rectangle, units-per-inch, and checksum and normalizes physical dimensions to points for displayed scale
- **AND** invalid, missing, or device-dependent physical metadata remains unknown with a stated reason rather than an assumed pixel density or baseline

### Requirement: Calibration corpus isolates size and structure effects
The diagnostic corpus SHALL use stable case identifiers and controlled baseline markers across Word and WPS, several inline structures, and multiple sizes so host, font, equation size, scaling, and insertion path are independently comparable. Multi-row matrices and `\begin{aligned}` systems (2+ rows) SHALL be excluded from corpus requirements and baseline gating.

#### Scenario: Compare small and large fractions
- **WHEN** the same fraction case is collected at 12pt and 72pt with fixed host and text font
- **THEN** the measurements distinguish size-dependent placement drift from equation depth and image scale

#### Scenario: Text and equation use different sizes
- **WHEN** a 24pt equation is inserted in 72pt text
- **THEN** the report retains both sizes separately and does not substitute the continuation size for equation rendering size

#### Scenario: Exclude multi-row matrices and aligned systems from baseline gating
- **WHEN** a diagnostic run prepares the controlled core corpus or encounters a multi-row matrix or `\begin{aligned}` system of equations in historical or supplied documents
- **THEN** those multi-row structures are not required for core baseline collection and are excluded from model fitting, MathType baseline parity, and cross-host display acceptance
- **AND** any historically collected or supplied multi-row cases are explicitly labeled out-of-scope rather than failing acceptance

### Requirement: Observed baseline error uses calibrated coordinates
Measured error SHALL use an explicit coordinate direction, physical units, measurement method, and uncertainty. Screen pixels SHALL require a known scale conversion. Exported PDF measurements SHALL be identified separately from screen observations. Glyph or image ink edges alone SHALL NOT be represented as the mathematical baseline.

#### Scenario: Compare host PDF output
- **WHEN** baseline reference coordinates can be established in a host-exported PDF
- **THEN** the report records signed equation-to-text baseline error in points with the measurement uncertainty and links the corresponding case

#### Scenario: Only an uncalibrated screenshot exists
- **WHEN** a screenshot has no reliable zoom or physical scale calibration
- **THEN** it can support qualitative inspection but is excluded from numerical coefficient fitting

### Requirement: Cross-host acceptance separates stored correctness and display tolerance
Stored DOCX correctness SHALL remain separate from display tolerance. For unscaled EqnTide insertion under the common Word policy, expected position SHALL be `-round(depth_pt * 2)` OOXML half-points. A stored mismatch SHALL fail independently of display agreement. Intended scaling/manual placement SHALL retain its recorded expected state.

#### Scenario: Display agreement hides a stored half-point error
- **WHEN** the common policy requires -39 half-points but the DOCX stores -38 half-points
- **THEN** stored-position correctness fails even if both applications render that same stored file within the display tolerance

### Requirement: Cross-host display differences have explicit project limits
Numerical acceptance for in-scope inline equations SHALL require max extreme <=0.5pt and median representative <=0.25pt, inclusive, in physical points. Multi-row matrices and `\begin{aligned}` systems (2+ rows) SHALL be excluded as out-of-scope. Limits SHALL be labelled project criteria, not app specs, quantum, or fitted offsets, and claims SHALL name tested cases/hosts.

#### Scenario: Matching output differs within project limits
- **WHEN** a calibrated host-pair group has per-equation absolute vertical differences of 0pt and 0.5pt with uncertainty that does not cross the boundaries
- **THEN** its maximum of 0.5pt and median of 0.25pt satisfy the inclusive numerical limits
- **AND** compatibility still requires its independent stored-data, content and formatting checks

#### Scenario: One numerical limit is exceeded
- **WHEN** either a group's maximum exceeds 0.5pt or its median exceeds 0.25pt
- **THEN** that group fails numerical acceptance even if a pooled aggregate across other sizes or paths passes

### Requirement: Cross-host differences use an identified measurement method
Baseline comparison SHALL use equation-to-body offsets, with their absolute difference as both per-equation statistics. Vector comparison SHALL require matching topology/points and validated transforms, relative to matching body origins: extreme = max(abs(point differences)); representative = abs(median(signed point differences)). Reports SHALL identify the method and SHALL NOT claim absolute baseline accuracy or screen equivalence from vector agreement.

#### Scenario: Vector comparison has no absolute baseline reference
- **WHEN** corresponding equation vector topology/control points and body-text origins are established in native Word/WPS PDFs but the intrinsic baseline is unknown
- **THEN** the report may assess cross-export compatibility using the per-equation extreme and representative point differences and the project limits
- **AND** it leaves absolute baseline accuracy and screen compatibility unassessed

### Requirement: Cross-host aggregation preserves equation weighting and coverage
Each in-scope equation SHALL contribute one extreme and one representative value regardless of its path/point count. Results SHALL be grouped by host pair/build, path, size, font/style and intended scale; pooled summaries SHALL NOT conceal failed or missing groups. Baseline/vector methods and PDF/screen observations SHALL remain separate. The normative median SHALL aggregate equation representatives, not pooled points.

#### Scenario: Complex outlines would dominate a point-weighted result
- **WHEN** matched equations contain different numbers of vector control points
- **THEN** each equation contributes its extreme once to the group's maximum and its representative once to the group's median
- **AND** additional points or passing groups cannot mask a failing group

### Requirement: Numerical tolerance does not excuse content or formatting damage
Compatibility SHALL require independent checks for formula content, requested size, surrounding font/continuation properties, clipping and overlap even when numerical differences pass. Reports SHALL retain line/page changes and visually review unexpected reflow.

#### Scenario: Numerical differences pass but content is damaged
- **WHEN** the measured differences satisfy the project limits but a formula is missing, clipped, overlapped or followed by incorrectly formatted text
- **THEN** the affected independent check fails and the result is not reported as compatible

### Requirement: Cross-host assessment retains uncertainty and missing evidence
Assessment SHALL retain units, transforms, case mapping, provenance and known uncertainty/resolution. Missing calibration or correspondence SHALL yield an unassessed numerical result. Known uncertainty straddling a limit SHALL yield an inconclusive result. Limits SHALL NOT increase by adding quantum or uncertainty.

#### Scenario: A measurement straddles the acceptance boundary
- **WHEN** known measurement uncertainty places a numerical result on both sides of an acceptance limit
- **THEN** the assessment reports that result as inconclusive and requests sufficient evidence rather than increasing the limit

#### Scenario: Evidence is only qualitative
- **WHEN** a case has no calibrated physical scale or reliable point correspondence
- **THEN** it remains numerically unassessed rather than receiving an assumed zero difference

### Requirement: Baseline comparison reports host rounding and held-out error
The analysis SHALL compare geometry-only placement with the current host behavior and candidate scale/offset models. It SHALL report Word and WPS results separately, separate WPS insertion paths, expose rounding effects, and evaluate candidates on cases excluded from fitting. Model fitting and held-out evaluation SHALL exclude multi-row matrices and `\begin{aligned}` systems of equations. Insufficient measurements SHALL produce an incomplete result rather than a claimed calibration.

#### Scenario: Compare WPS interactive and batch placement
- **WHEN** matching formulas are inserted interactively and through batch Toggle TeX
- **THEN** the report shows requested, host-observed, and saved positions separately and identifies any quantization difference

#### Scenario: Reference host is unavailable
- **WHEN** native MathType or a target host cannot be run
- **THEN** available analysis still completes with a coverage manifest showing the missing reference cells
- **AND** the report does not claim validation for the missing cells

### Requirement: Diagnostics preserve production and continuation behavior
Baseline collection SHALL be opt-in and SHALL preserve source documents. It SHALL NOT change normal equation placement constants, renderer layout, image dimensions, font continuation, or presentation behavior. Recommendations to change production placement SHALL cite measured evidence and identify their validated host coverage.

#### Scenario: Measure an insertion and reopen it
- **WHEN** an equation is inserted, edited, toggled, saved, reopened, and examined for baseline drift
- **THEN** the diagnostic records the observations without modifying the original file
- **AND** the verification includes text continuation size, bold/italic, and existing following text as regression checks

### Requirement: Baseline modeling is independently implemented from output evidence
The baseline model SHALL be independently implemented from measured application outputs and publicly documented format parameters. MathType-created samples SHALL serve as output references. This workflow SHALL NOT obtain, extract, copy, translate, or use MathType source code, template macro code, decompiled binaries, or internal algorithms to implement the model.

#### Scenario: User provides a MathType-created document
- **WHEN** the user supplies an existing DOCX typed with MathType and optionally its host-exported PDF
- **THEN** the diagnostic inventories observable equation geometry and placement without modifying the source or extracting application code
- **AND** missing metadata and controlled test cases are identified separately

#### Scenario: Report recommends a coefficient
- **WHEN** the analysis recommends a baseline scale or offset coefficient
- **THEN** its provenance identifies the measurements or publicly documented format parameters supporting the independent model
- **AND** no MathType implementation code is a dependency or implementation input
