# Design

## Context

See proposal.md for the motivation. `EmfPreview.depth_pt` is `(desc + pad_y) / PX_PER_PT`, measured from the layout baseline to the image bottom, so padding is already included. The image EMF header stores both logical bounds and a physical frame rounded to hundredths of a millimetre. `make_object_run` stores `w:position = -round(depth_pt * 2)` in half-points.

At the start of collection WPS normal insertion requested `-(depth_pt + equationFontPt * 0.045)` rounded to a tenth before host assignment. Its direct batch formatter truncated that positive drop to whole points. Those policies remain historical comparison inputs, not evidence that a coefficient or a claimed host quantum is correct. The user subsequently authorized Word's common half-point formula in WPS and preserving the object run's XML position instead of assigning it again through the API. A 13pt integral saved at -19pt instead of the required -19.5pt motivated the XML-preservation fix; the retest and Edit/Toggle/batch samples retain the expected half-points. These are observed cases, not a general API readback/quantum sweep.

The prior change has user-confirmed Word/WPS font continuation behavior. Existing visual sheets exercise renderer layout, not host placement relative to body text. A MathType-created DOCX supplies observable placement data, not the MathType implementation. Its run position alone does not establish the equation's intrinsic baseline depth.

## Goals / Non-Goals

Goals: collect enough traceable measurements to explain the placement difference; isolate padding, scale, host quantization, and text/equation size; produce a repeatable report with calibrated error and uncertainty; assess bounded cross-host display compatibility independently of stored DOCX correctness.

Non-goals: automatic adoption of production coefficients by diagnostic tooling, replacing font metrics, requiring proprietary MathType DLLs, batch performance tuning, display equations, multi-row matrix or `\begin{aligned}` system-of-equations baseline calibration/MathType parity/cross-host display gating (such structures always span at least two rows and do not require identical vertical placement across Word, WPS, or MathType), OMML layout, presentation hosts, or automatic modification of user documents. The separately user-authorized common position policy is context for comparing snapshots, not a fitted coefficient or an automatic consequence of a tolerance pass.

## Decisions

### 0. Independent measurement-based implementation

Use user-provided DOCX/PDF output, host observations, and publicly documented OOXML/EMF/WMF parameters as the evidence boundary. Build the baseline model independently in EqnTide. Do not obtain or extract MathType source, template macro code, decompiled binaries, or internal algorithms as part of this change, and do not copy or translate them into EqnTide. The earlier font investigation is not an implementation input to this baseline model. Each coefficient must be traceable to measurements or an explicitly cited public format parameter.

A user may supply an ordinary document already typed with MathType; the collector must accept it without requiring a regenerated corpus. Preserve it unchanged, inventory usable equations, record supplied host/MathType versions, body/equation fonts and sizes, any manual shifts or image scaling, and list missing metadata or controlled cases. Optional PDF should be exported from the same source document by the identified host. Original output observations and independent EqnTide predictions remain separate datasets.

### 1. Collect three distinct layers

Use a developer-only tool under `scripts/` with regression tests under `tests/python/`, plus a stable fixture manifest and host instructions under `tests/`. Use existing renderer/service APIs to generate equations and record geometry. If renderer metrics cannot be exported without an addition, provide a narrowly scoped opt-in test/example exporter, not a normal bridge response change.

| Layer | Values to collect | Interpretation |
| --- | --- | --- |
| Generation | case id, LaTeX/MathML hash, engine/version, equation font, equation size, width/height/depth, source preview hash | Renderer facts; depth includes padding |
| DOCX | part/story, equation id, ProgID, media/embedding relationships, full object field span, raw/effective rPr including size/position, pPr/style/default inheritance, VML/DrawingML physical dimensions, EMF physical frame/logical bounds and WMF placeable bounds/units-per-inch | Persisted placement; keep unresolved inheritance explicit |
| Host/visual | OS and host build, installed fonts/substitution, insertion path, requested/readback/saved Font.Position, shape dimensions, zoom/DPI, PDF export settings, text baseline, equation marker baseline, uncertainty | Host behavior and actual observed alignment |

Normalize point values while retaining original half-points, twips, EMUs, and 0.01mm values. Preserve unknown depth for native MathType OLE; do not derive it from MTEF size settings, font descent, or visible ink. Additional baseline metadata is usable only when supplied as application output with a documented unit and provenance; no MathType DLL integration or macro extraction is required. No third-party template binaries are redistributed as fixtures.

WMF reference previews use the public MS-WMF META_PLACEABLE header when present. Preserve its signed bounding rectangle, units-per-inch (`Inch`), checksum, and normalized point dimensions. Compute each physical extent as `extent * 72 / Inch`; never assume the common 1440 units/inch value. Validate the placeable and standard headers before using the dimensions. A malformed header, zero units-per-inch, non-positive bounds, or a standard WMF without a physical header yields unknown dimensions with an explicit reason. Window extents alone do not establish a physical frame for device-dependent WMF. This is diagnostic geometry only; it does not infer mathematical baseline depth or read MTEF/application comments. Source: [MS-WMF META_PLACEABLE](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-wmf/828e1864-7fe7-42d8-ab0a-1de161b32f27).

Identify objects via part + relationship + deterministic row identifiers, not byte offsets alone. Document-level ids must survive save/reopen or be remapped with ambiguity reported. Never assume every OLE field spans one character. Extract effective formatting through style chains where resolvable, and distinguish explicit zero, inherited values, and unresolved values.

### 2. Controlled corpus and staged host collection

Each row has a case id and body text before/after the object, including `Hx` and `gp` to expose baseline versus descender confusion. Each structural formula includes a leading baseline-level `x+` probe, with an unprefixed companion for final visual checks. The probe is part of the equation, not a body-text character. Never identify its baseline solely from the bottom of its visible glyph.

Core phase: Times New Roman, regular, auto/single line spacing; sizes 12, 24, 48, 72pt; seven inline structures below (28 rows per engine/host). Keep text and equation size equal initially.

| Id | Probe formula | What it isolates |
| --- | --- | --- |
| simple | `x` | Small image depth and padding |
| descender | `x+g_p` | Natural descender and subscript |
| superscript | `x+x^2` | Asymmetric ascent |
| fraction | `x+\frac{1}{2}` | Fraction geometry |
| display-fraction | `x+\dfrac{1}{2}` | Tall inline content |
| radical | `x+\sqrt{x_i+1}` | Root and subscript |
| integral | `x+\int_0^1 t\,dt` | Operator depth and limits |

Multi-row structures that span at least two rows—specifically matrices (e.g. `pmatrix`/`matrix`) and systems of equations using `\begin{aligned}`—are excluded from the core corpus, host review, model fitting, MathType baseline matching, and cross-host display tolerance gating. Earlier 32-row historical artifacts already collected (such as the controlled Word LTSC 2024 save/reopen bundle) remain immutable on disk; any `matrix` or `\begin{aligned}` rows present in historical or user-supplied evidence are explicitly labeled out-of-scope / non-gating rather than regenerated, silently dropped, or counted as failures.

Collect EqnTide Insert rows on Word/Windows and WPS on available Windows/Linux builds. Collect native MathType-created reference DOCX on Word when available, with matching equation size and recorded MathType font/style settings. Inspect a saved copy in WPS, then re-save/export it separately so cross-host normalization is measurable. Different MathType/STIX glyph outlines must not be mistaken for baseline displacement.

Second phase: use simple, display-fraction, and integral cases at 12/72pt; vary Times New Roman versus Arial, regular/bold/italic, equation 24pt in 72pt text and the reverse, and displayed image scales 50/100/150 percent. Use fresh copies, explicit size settings, and one changed variable per comparison. Record actual substituted fonts; a missing font is a coverage gap, not a substitute labelled with the requested font name.

Path/lifecycle phase: for the same subset compare Insert, Edit, single Toggle TeX, and batch Toggle TeX (WPS direct and non-direct paths); compare within a sentence, paragraph end, and a table cell. Test save/reopen, move left/right and return from a smaller-font paragraph, and continued typing. Add fixed line spacing only as a clipping stress test and report it separately from unconstrained alignment. Keep document and actual equation dimensions unchanged across lifecycle comparisons.

### 3. Measure physical error and host quantization

Prefer original DOCX + PDF exported by the actual tested host + generation manifest + host/environment notes. Screenshots are supplemental; record zoom, OS scaling, image dimensions, and a physical calibration reference before converting pixels to points. Do not infer the effective baseline from caret height or Ribbon font size. PDF export is its own output path and does not prove on-screen alignment; collect both observations for representative rows.

Use body text PDF origins when available. For the equation probe, map known renderer baseline coordinates through the full image frame and placement transform, or derive them from a calibrated glyph transform with known font metrics. Diagnostic-only previews can overlay the renderer baseline to validate this mapping. Native MathType references may require documented manual landmark measurement or user-supplied application-output metadata. If a baseline cannot be established with a stated uncertainty, retain the case as qualitative/unknown and exclude it from fitting. Cropped ink bounding boxes are insufficient because they omit padding and glyph bearings.

Use downward-positive page coordinates:

```text
error_pt = equation_baseline_y - surrounding_text_baseline_y
scale_y = displayed_image_height_pt / source_frame_height_pt
geometry_position_pt = -scale_y * renderer_depth_pt
ideal_position_pt = measured_position_pt + error_pt
```

The last relation assumes the host's observed position uses Word's positive-raises convention; verify this with a controlled sweep before fitting. Sweep requested position over -2..+2pt in 0.25pt increments on simple and display-fraction cases at 12/72pt, recording API readback, saved w:position, and observed movement. Measure the host quantum and export uncertainty instead of assuming the property's supported precision. Frame rounding must be retained in scale uncertainty.

### 4. Compare models; do not adopt a coefficient from one sample

Evaluate geometry-only placement, version-identified Word/WPS policies, and a host-specific candidate `position = -scaled_depth - a * equation_font_pt - b`. Retain pre-unification WPS interactive/direct policies as historical inputs separately from the common XML-position policy; record the policy identity and relevant source/build provenance. Test surrounding text size separately; add it as an explanatory variable only if the controlled mixed-size/font data supports it. Compare observed insertion paths separately rather than assuming equivalent API normalization. Avoid fitting the same equation at multiple sizes into both training and hold-out groups without tracking that dependency.

Fit on 12/24/72pt simple, descender, fraction, and radical cases (12 rows); hold out 48pt and the superscript, display-fraction, and integral structures (16 rows). Exclude multi-row matrices and `\begin{aligned}` systems of equations from fitting, hold-out evaluation, MathType baseline parity, and cross-host display gating. Report median, maximum absolute and signed errors, residuals versus size/depth/scale, and uncertainty per host/path/font. Classify residuals relative to observed position quantum / 2 plus measurement uncertainty; do not claim a candidate improves alignment when improvement is below measurement resolution. Keep reference agreement separate from absolute baseline error; native MathType placement is a comparison, not unquestionable ground truth.

A report can be complete for the collected hosts while clearly declaring missing cells. If core host/geometry measurements needed to identify coefficients are missing, the recommendation is explicitly inconclusive with the exact next measurements listed. This change's output is diagnostics and a calibration report, not a production alignment fix.

### 5. Accept bounded cross-host differences independently of stored correctness

The user-approved project limits for in-scope inline equations are `max(extreme_per_equation) <= 0.5pt` and `median(representative_per_equation) <= 0.25pt`, inclusive and applied together. They are display compatibility criteria, not Word/WPS guarantees, fitted baseline offsets or assumptions about host quantum. The same limits apply across sizes, including 13pt supplemental samples and the core 12/24/48/72pt cases. They do not require byte/pixel identity and do not expand with font size, measured quantum or uncertainty. Multi-row structures spanning at least two rows—specifically matrices and `\begin{aligned}` systems of equations—are excluded from these display tolerance gates and from MathType baseline parity, as identical vertical placement across Word, WPS, and MathType is not required for them.

Stored data is checked first against the expected state for that case. For an unscaled insertion under the common Word policy, `w:position` must equal `-round(depth_pt * 2)` half-points. Thus storing -38 instead of -39 fails the stored-position check even if Word and WPS agree when displaying that already incorrect file. Content, requested equation size and surrounding font/continuation properties are independent checks. Intentional scaling/manual placement must retain its recorded expectations rather than be silently normalized away.

Use physical, downward-positive coordinates relative to the corresponding body-text origin. For calibrated equation baselines, the absolute difference between the hosts' equation-to-body baseline offsets supplies both per-equation statistics. If only corresponding vector output is available, compute instead:

```text
relative_vector_y(host, equation, point) = vector_y_pt - body_origin_y_pt
point_difference = relative_vector_y(WPS) - relative_vector_y(Word)
extreme_per_equation = max_over_matching_points(abs(point_difference))
representative_per_equation = abs(median_over_matching_points(point_difference))
```

The vector method requires matching formula identity, painted-path topology/control-point correspondence and validated PDF transforms. It includes actual scale/placement differences. Label it cross-export graphics agreement; it cannot establish an intrinsic mathematical baseline or live screen equivalence. Do not substitute an ink bounding box for either method.

Each in-scope equation receives one vote, not one vote per control point or glyph. The maximum uses each equation's extreme to retain outliers, while the normative median uses each equation's representative to describe typical relative displacement. It does not pool all points across equations. Report both statistics within each host-pair/build, insertion-path, size, font/style and intended-scale group. Retain signed/raw point differences where available. Pooled summaries are supplementary and cannot conceal a failed or missing group. Keep PDF/screen observations and baseline/vector methods separate.

Retain measurement uncertainty/resolution with the raw evidence. Missing units, calibration or correspondence yield an unassessed numerical result; a known uncertainty interval straddling a limit yields an inconclusive assessment, not a raised tolerance. Multi-row matrices and `\begin{aligned}` systems of equations present in historical or supplied datasets are reported explicitly as out-of-scope / non-gating rather than failing acceptance or being silently omitted. Numerical pass/fail does not replace checks for lost content, clipping, overlap or incorrect formatting. Record line/page changes and visually inspect unexpected reflow; shared intentional blank pages are not equation-placement errors. A subset pass names its tested cases and hosts and does not close untested lifecycle or calibration cells.

Required verification includes exact-boundary acceptance, just-over-boundary rejection for either limit, one-equation weighting, a failing subgroup hidden by a pooled median, a stored half-point mismatch despite visual agreement, uncertainty straddling a boundary, vector-only reporting without an absolute baseline claim, out-of-scope exclusion of multi-row matrices and `\begin{aligned}` systems, and incomplete/qualitative-only evidence. Existing cross-export evidence must be reassessed using these explicit aggregates rather than reusing a differently defined historical median.

## Risks / Trade-offs

- Font substitution or equation font differences confound apparent alignment -> record actual fonts and compare baseline coordinates rather than glyph height.
- Host-normalized XML hides requested values -> retain generation, API readback, pre-save, and post-save evidence separately.
- DOCX omits authoritative depth or inherited position is unresolved -> mark unknown; never fill missing values with zero.
- Native MathType or Word may be unavailable -> provide a small host collection checklist and coverage manifest; do not block extraction tooling or invent reference measurements.
- Full Cartesian matrices are expensive -> collect the core 28 rows (7 non-matrix inline structures) first, then the controlled subset and lifecycle checks.
- Display tolerance can hide data corruption or unsupported coverage claims -> report stored correctness and independent visual/content checks separately; retain failed and missing groups.

## Migration Plan

No document migration or default behavior change. Generate into a separate output directory from immutable source copies. Diagnostic outputs can be deleted without affecting application state. Any later production formula change requires its own evidence-backed change and regression checks against the confirmed font-continuation behavior.
