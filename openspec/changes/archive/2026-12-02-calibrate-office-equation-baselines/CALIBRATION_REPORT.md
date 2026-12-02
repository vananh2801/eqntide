# Office baseline calibration: inconclusive pending host API sweeps

This report's policy comparisons describe the diagnostic snapshot before the
user-requested production change on 2026-12-01. WPS Writer now uses Word's
half-point position formula; see [the policy change](WPS_WORD_POSITION_POLICY.md).
Historical measurements and model inputs are retained unchanged. The change is
an explicit user decision, not a fitted calibration result.
The later [native WPS Insert sample](WPS_INSERT_REVIEW.md) matches three renderer
previews exactly and exposes a stored -19pt integral position versus Word's
-19.5pt calculation. The follow-up fix preserves the shared XML position without
reassigning it through the host API. The subsequent
[real WPS Insert/save retest](wps-insert-retest.json) retains the expected -19.5pt
for the same 13pt integral and preview hash.
The subsequent [WPS Edit/Toggle/batch stored-output review](WPS_LIFECYCLE_REVIEW.md)
confirms eight further positions at 13/72pt, all matching Word's calculation.
Their [native Word/WPS PDF comparison](WPS_CROSS_APP_REVIEW.md) subsequently
confirmed matching content and page assignments for all eight equations; the
largest corresponding vertical vector-point difference relative to body text is
0.2556pt. This is cross-export agreement, not an absolute baseline calibration.

The controlled WPS/Windows core bundle (`WPS Office Writer 2026 Update
12.1.0.29681`, 64-bit, Windows 10 22H2) has been collected on the exact same
input `core.docx` (`fa439074dd1e35b7...`) used for the controlled Word LTSC
2024 bundle (Task 3.3 complete). All 64 stored preview hashes and half-point
`w:position` values remain unchanged across original, saved, and reopened copies;
saved-to-reopened PDF probe drift is `0.0000pt`; and across all 28 in-scope core
inline rows (12/24/48/72pt), WPS and Word pass the project's cross-host display
acceptance criteria under both vector control-point agreement and calibrated
EMF/PDF probe baseline-offset comparison (even at the full conservative
uncertainty upper bound). See [the WPS core summary](wps-results.json),
[the core Word-vs-WPS comparison](core-word-wps-comparison.json), and
[the cross-host acceptance reassessment](cross-host-acceptance.json).

Remaining interactive lifecycle checks on Windows Word/WPS (paragraph-end,
table-cell, navigation, return from smaller font, continued typing, font/style
variants, and separate fixed-line-spacing clipping) were confirmed passing live
by the user on 2026-12-02 without saving output files to disk (Task 4.2
complete). Those interactive checks are recorded explicitly as
`user-confirmed-interactive-pass-without-saved-artifact` in
[host-coverage.json](host-coverage.json) and are never substituted for hashed
numerical PDF/screen evidence.

Multi-row structures that span at least two rows—specifically matrices and
`\begin{aligned}` systems of equations—are excluded as out-of-scope / non-gating
for core collection, model fitting, MathType baseline parity, and cross-host
display acceptance. The active core manifest covers 7 inline structures across
12/24/48/72pt (28 rows). Earlier 32-row historical artifacts (the controlled Word
LTSC 2024 and WPS 2026 save/reopen bundles created from the identical 32-page
input) remain unchanged on disk with their 4 historical `matrix` rows treated as
out-of-scope rather than regenerated or discarded.

The diagnostic tooling and generated corpus are ready. Six matching Word/Windows
print PDFs have been supplied and inventoried. Controlled Word and WPS
save/reopen bundles and screen captures have been measured as described below.
The later [Word macro output review](WORD_MACRO_REVIEW.md) covers user-executed
Insert, Edit, single/batch Toggle and cursor/format cases, including a reopened
copy of the cursor/format document.
The subsequent [Word-to-WPS PDF review](WPS_OPEN_REVIEW.md) compares six WPS
exports against the corresponding Word exports. All 36 equation vector paths
match in topology; the maximum vertical control-point difference relative to
body text is 0.2341pt.
No fitted production placement coefficient is adopted from the supplied evidence:
host API requested/readback/saved-XML sweeps remain absent for both Word and WPS,
and the six original MathType DOCX files do not supply authoritative intrinsic
baseline depth or calibrated screen/PDF baselines. Generated and synthetic data
are kept separate from application observations.

## Evidence and coverage

- [Reference inventory](intake-summary.json): 6 unchanged user DOCX sources,
  8,403 XML object records, including 7,533 Equation.3/Equation.DSMT4 records.
  These counts include alternate markup branches and are not deduplicated counts
  of physical equations. SHA-256 hashes identify the exact inputs.
- WMF placeable geometry is available for 7,858 preview references. Together with
  EMF, displayed scale is known for 7,912 object records. Missing/ambiguous frames
  and source equation depth remain unknown.
- [PDF reference inventory](pdf-reference-summary.json): 6 user-confirmed
  Microsoft Word/Windows DOCX/PDF pairs, 265 pages and 50,392 unclassified text
  origins. PDF titles identify Microsoft Word and the producer is Microsoft:
  Print To PDF. Those older print files do not embed a Word build; exact printer
  scaling/settings remain unknown. The controlled bundles record their builds separately.
  All PDF/DOCX inputs retain their hashes. Four source documents use approximately
  A4 pages while all PDF pages are Letter, so 100% print scale cannot be assumed.
  The first page of each original PDF was visually inspected; this is reference
  inspection, not a claim that every original page has been visually audited.
- [Core manifest](cases.json): 28 in-scope structure/size cases (7 inline
  structures × 4 sizes, excluding multi-row matrices and `\begin{aligned}`
  systems); 56 probe/companion equation records with real renderer
  dimensions/depth in `target/baseline/corpus/`. The earlier 32-row manifest is
  preserved at [cases-historical-32.json](cases-historical-32.json) for reading
  the immutable historical Word and WPS bundles created from `fa439074dd1e35b7...`.
- [Controlled comparisons](controlled-comparison.json): 42 matched generated
  comparisons for fonts/styles, mixed text/equation sizes and 50/100/150% scale.
  Local font resolution/substitution is identified; actual host font selection
  remains unmeasured.
- [Coverage/lifecycle matrix](host-coverage.json): Both Word/Windows and
  WPS/Windows controlled open/save/reopen outputs, native host PDFs, reviewed
  screenshots, and lifecycle matrices are recorded with explicit provenance
  separating hashed raw files from user-confirmed interactive checks without
  saved artifacts. Host API readback sweeps remain pending. WPS/Linux is
  installed locally but this session exposes no native host API/UI control for
  executing its insertion and lifecycle checks, so WPS/Linux remains unavailable.
  Native MathType controlled reference rows remain unavailable.
- The 32-page PDF under `target/baseline/rendered/` is a user-authorized
  LibreOffice 26.8.3.1 preview, visually inspected page by page for clipping,
  wrapping and missing glyphs. It is not Word/WPS evidence. Visible placement
  differences are retained; they do not calibrate another application's policy.
- [Annotated transform](annotated-transform.svg) and [its observation record](annotated-observation.json)
  are synthetic worked examples using an actual exported renderer baseline. They
  demonstrate full-frame mapping and uncertainty, and are excluded from fitting.

## Cross-host display acceptance reassessment

All supplied Word/WPS pairs were reassessed in
[cross-host-acceptance.json](cross-host-acceptance.json) using the user-approved
project criteria: `max(extreme_per_equation) <= 0.5pt` and
`median(representative_per_equation) <= 0.25pt` (inclusive, applied together,
one vote per in-scope equation, grouped by host/build, path, size, font/style,
scale, and policy). These are project display criteria, not Word/WPS application
specifications, host quantum, or fitted coefficients. Stored DOCX half-point
correctness (`w:position == -round(depth_pt * 2)` for unscaled common-policy
insertions) and independent content/formatting checks are evaluated separately.
Multi-row matrices and `\begin{aligned}` systems of equations are out-of-scope /
non-gating.

| Dataset / policy provenance | Method & medium | Subgroups (eqs) | Stored DOCX | Display tolerance (worst subgroup max / median) | Content & formatting | Overall compatible |
| --- | --- | ---: | --- | --- | --- | --- |
| `core-word-wps-comparison.json` (`common-word-xml-position`, 28 in-scope core rows, 12/24/48/72pt, + 4 historical matrix rows out-of-scope) | PDF vector | 4 (56 in-scope eqs; 8 oos) | passed (all 64 match Word half-points) | passed across all 4 sizes (`12pt`: `0.1604pt`/`0.0302pt`; `24pt`: `0.2117pt`/`0.0649pt`; `48pt`: `0.1995pt`/`0.0433pt`; `72pt`: `0.2270pt`/`0.0547pt`) | passed | **yes (controlled open/save PDF-vector subset)** |
| `core-word-wps-comparison.json` (`common-word-xml-position`, 28 in-scope core probes, 12/24/48/72pt, + 4 historical matrix probes out-of-scope) | PDF calibrated baseline | 4 (28 in-scope probes; 4 oos) | passed (all 32 match Word half-points) | passed across all 4 sizes even at combined conservative uncertainty upper bounds (`12pt`: `0.1090pt`/`0.0270pt`; `24pt`: `0.1735pt`/`0.0547pt`; `48pt`: `0.1314pt`/`0.0142pt`; `72pt`: `0.1633pt`/`0.0544pt`) | passed | **yes (controlled open/save PDF calibrated-baseline subset)** |
| `wps-insert-review.json` (`pre-xml-preservation-wps-insert`, 13pt Insert) | PDF vector | 1 (3 eqs) | **failed** (`-38` vs `-39` half-points on 13pt integral) | passed (`0.1056pt` / `0.0779pt`) | passed | **no** |
| `wps-insert-retest.json` (`common-word-xml-position`, 13pt Insert retest) | none supplied | 1 (1 eq) | passed (`-39` / `-39`) | unassessed (no PDF pair collected) | incomplete (no visual PDF) | **no** |
| `wps-cross-app-review.json` + `wps-lifecycle-review.json` (`common-word-xml-position`, Edit/Toggle/batch 13 & 72pt) | PDF vector | 4 (8 eqs) | passed (all 8 match Word half-points) | passed (`0.2555pt` / `0.2221pt` on 13pt Edit & single Toggle; `0.1345pt` / `0.0989pt` on 13pt batch; `0.0883pt` / `0.0646pt` on 72pt batch) | passed (shared blank p.3 in both exports noted) | **yes (named add-in PDF-vector subset only)** |
| `wps-open-review.json` (`word-authored-opened-in-wps`, 6 files, 12 & 72pt TNR regular/bold/italic & Arial) | PDF vector | 18 (36 eqs) | unassessed (no WPS-resaved DOCX supplied) | passed across all 18 subgroups (`<=0.2341pt` max, `<=0.1328pt` median) | passed | **no (stored WPS round trip unassessed)** |

Vector PDF comparisons measure **cross-export graphics agreement**, not absolute
intrinsic baseline accuracy; only the calibrated EMF/PDF probe baseline dataset
establishes absolute PDF baseline agreement. Neither PDF method establishes
live on-screen equivalence or host API readback quantization.

## Lifecycle verification matrix (Task 4.2)

Recorded in [host-coverage.json](host-coverage.json) with strict provenance
distinctions:

| Host | Hashed raw DOCX/PDF evidence | User-confirmed live interactive pass (no saved files, 2026-12-02) | Unavailable / N/A |
| --- | --- | --- | --- |
| `word-windows` | `insert`, `edit`, `single-toggle`, `batch-toggle`, `sentence`, `paragraph-end`, `table-cell`, `save-reopen`, `navigate-left-right`, `return-from-smaller-font`, `continued-typing`, `size-bold-italic-following-text` (`01_insert`..`05_cursor_format_reopened`, `baseline_word/`) | `fixed-spacing-clipping` (separate clipping stress test) | `wps-direct-batch`, `wps-normal-insert` (not applicable) |
| `wps-windows` | `insert` / `wps-normal-insert` (`07_insert_wps.docx` stored `-39` half-points), `edit` (`08_edit_wps`), `single-toggle` (`09_toggle_wps`), `batch-toggle` / `wps-direct-batch` (`10_batch_wps`), `sentence`, `save-reopen` (`baseline_wps/`: 0.0pt reopen drift) | `paragraph-end`, `table-cell`, `navigate-left-right`, `return-from-smaller-font`, `continued-typing`, `size-bold-italic-following-text`, `fixed-spacing-clipping`, plus wider interactive Insert | — |
| `wps-linux` | none | none | All 15 lifecycle operations explicitly `unavailable` |

## Controlled Word LTSC 2024 save/reopen measurement

The user supplied the controlled Word/Windows bundle, both native Word PDF
exports, notes and 33 screenshots covering all 32 historical case pages (28
in-scope inline cases plus 4 historical out-of-scope `matrix` pages). Word build
is 2408 (16.0.17932.21140), 64-bit, on Windows 10 22H2 with display scale 125%
and Word zoom 100%. Both PDF exports retain 32 pages at 684 x 864pt.

All 64 stored preview hashes match original renderer output. Word normalizes
VML width/height on the first save; those stored dimensions and positions remain
identical after reopening. PDF Form dimensions can differ from saved VML values
by about 0.25pt, so a BBox-only transport is not used for the numerical result.
Instead, each leading `x` probe is registered using 125 matching EMF/PDF vector
control points with identical path topology. Source logical-window baseline,
PDF Form matrix and page CTM establish the baseline independently of ink bounds.
See [raw-result summary](word-results.json) and [screen correspondence](word-screen-map.json).

| Word PDF stage | Historical probe cases (28 in-scope + 4 historical matrix) | Median absolute error | Maximum absolute error | Maximum conservative allowance |
| --- | ---: | ---: | ---: | ---: |
| saved | 32 | 0.1633pt | 0.3213pt | 0.0837pt |
| reopened | 32 | 0.1588pt | 0.4158pt | 0.0842pt |

Positive error means the equation baseline is below the surrounding prose.
Those historical summary numbers predate excluding `matrix`; under the updated
split, future fitting uses 12 in-scope training rows (`simple`, `descender`,
`fraction`, `radical` at 12/24/72pt) and 16 hold-out rows (all 48pt plus
`superscript`, `display-fraction`, `integral`), with `matrix` and
`\begin{aligned}` excluded as out-of-scope. The largest estimated reopen change
is 0.1129pt, below the combined conservative allowance for its two measurements;
no reopen change exceeds that allowance. This does not assert exact zero drift.

The supplied Word screenshots remain qualitative screen evidence. They confirm
case coverage and display settings but do not independently establish numerical
screen baselines. Host API position readbacks and sign/quantum sweeps remain
absent.

## Controlled WPS Office Writer 2026 save/reopen measurement

The user supplied the controlled WPS/Windows bundle (`mathtype_ex/baseline_wps/`)
created from the exact same `core.docx` (`fa439074dd1e35b7...`) used by Word:
original, saved (`core_wps_saved.docx`), and reopened (`core_wps_repoened.docx`,
preserved with original filename), both native WPS PDF exports (`Creator: WPS Docs`,
32 pages at 684 x 864pt, actual size without scaling), `note.txt`, and 16
representative screenshots with Ruler and Gridlines enabled. Host build is
`WPS Office Writer 2026 Update 12.1.0.29681` (64-bit) on Windows 10 22H2 with
display scale 125%.

All 64 stored preview hashes match original renderer output across original,
saved, and reopened copies. On first save, WPS normalizes VML width/height to
0.05pt (1 twip) increments while keeping **all 64 `w:position` half-point values
strictly unchanged** (0 position changes, including every `.5pt` half-point
offset such as `-5.5pt`, `-9.5pt`, `-18.5pt`, `-21.5pt`, `-36.5pt`, `-54.5pt`,
and `-75.5pt`); zero stored fields change from saved to reopened. WPS exports
equation graphics as inline clipped vector paths under page CTM `[1, 0, 0, -1, 0, 864]`
rather than Form XObjects; each leading `x` probe registers identically via all
125 matching EMF/PDF vector control points independently of ink bounds. See
[WPS core summary](wps-results.json), [WPS screen correspondence](wps-screen-map.json),
and [WPS clean-copy verification](wps-verification.json).

| WPS PDF stage (28 in-scope probes) | Subset | Count | Median signed error | Median absolute error | Maximum absolute error | Maximum conservative allowance |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| saved | all in-scope | 28 | +0.1501pt | 0.1547pt | 0.3077pt | 0.0833pt |
| saved | training (12/24/72pt) | 12 | +0.0708pt | 0.1191pt | 0.3077pt | 0.0833pt |
| saved | hold-out (48pt + 3 held-out structures) | 16 | +0.1620pt | 0.1622pt | 0.3077pt | 0.0833pt |
| saved | out-of-scope historical `matrix` (non-gating) | 4 | +0.0833pt | 0.0833pt | 0.1434pt | 0.0833pt |
| reopened | all in-scope | 28 | +0.1501pt | 0.1547pt | 0.3077pt | 0.0833pt |

Saved-to-reopened WPS PDF probe drift is `0.0000pt` across all 32 rows (0 rows
exceeding combined conservative allowance). The 16 reviewed WPS screenshots
confirm visual alignment at 12pt (all 7 in-scope structures plus historical
`matrix-12pt` at 183% zoom) and 72pt (6 of 7 in-scope structures plus
`matrix-72pt` at 123–183% zoom; `display-fraction-72pt` was not captured, while
`integral-72pt` has both probe and lower companion views). Like Word's
screenshots, they remain qualitative screen evidence (`baseline_error_pt: null`,
`fit_eligible: false`).

## Models and unavailable residuals

Use downward-positive page coordinates. The analyzer computes equation baseline
from frame top plus scale times known source baseline, then subtracts the body
baseline. Ideal positive-raises position is observed position plus measured error;
this relation is eligible for fitting only after a host sweep verifies its sign.

The analyzer compares geometry-only `-scaled_depth`, current Word half-point
rounding, WPS normal insertion (tenth-point request followed by an empirically
measured host quantum), WPS direct insertion (tenth-point rounding followed by whole-point truncation), and an
independent candidate `-scaled_depth - a * equation_size - b`. Current-policy
models assume original insertion positions are retained when an image is manually
scaled afterwards. Actual saved XML/readback must establish whether this assumption
holds for each host and insertion path. Nearest-quantum predictions are explicit
model assumptions; observing a lattice alone does not establish whether a host
rounds to nearest, truncates or follows another assignment rule.

The current `0.045` WPS constant is an existing EqnTide policy, not a measured
MathType parameter. Its provenance is the repository's WPS add-in placement code
and the change design. See `wps-addin/main.js` direct formatter and normal insertion,
and `wps-addin/taskpane.js` insertion. It is only a comparison baseline. No coefficient was
obtained from MathType implementation code or adopted from these inputs.

Training uses simple/descender/fraction/radical at 12/24/72pt (12 rows). All 48pt
rows and superscript/display-fraction/integral structures (16 rows) are held out.
Multi-row matrices and `\begin{aligned}` systems of equations are excluded from
fitting, hold-out evaluation, MathType baseline parity, and cross-host display
acceptance. The analyzer reports signed and absolute median/maximum residuals and
per-row uncertainty, size, depth, scale and host quantum separately by
host/path/font/style. Candidate quantized predictions remain unknown when the host
quantum is unknown. Residual resolution is host quantum / 2 plus measurement
uncertainty; improvement below that threshold does not establish a better policy.

| Host/path | Calibrated rows | Observed quantum | Candidate a / b | Held-out residual |
| --- | ---: | --- | --- | --- |
| Word/Windows generated-file save/reopen | 28 in-scope (+ 4 historical matrix) probes, two stages | API unknown | not fitted | measured in Word table above |
| WPS/Windows generated-file save/reopen | 28 in-scope (+ 4 historical matrix) probes, two stages | API unknown (half-point `w:position` preserved in saved XML/PDF) | not fitted | `0.1622pt` median abs / `0.3077pt` max abs (0.0pt reopen drift) |
| Word/Windows add-in Insert/Edit/Toggle | 0 numerically calibrated; six output cases per operation reviewed separately | unknown | unavailable | unavailable |
| WPS/Windows add-in normal and direct paths | 0 numerically calibrated; 8 post-fix PDF-vector rows reassessed above | unknown | unavailable | unavailable |
| WPS/Linux normal and direct paths | 0 (unavailable) | unknown | unavailable | unavailable |
| Native MathType controlled reference | 0 (unavailable) | unknown | not fitted | unavailable |

Synthetic regression cases recover an injected offset (a=0.05, b=0.2pt) and
evaluate a known 0.25pt host quantum with held-out error bounded by half that
quantum. A separate requested/readback sweep recovers an injected 0.5pt quantum. These values
are deliberately injected test data, not measurements or production recommendations.
Additional tests cover signed offsets, non-unit scaling, uncertainty propagation,
unknown readbacks, multi-row matrix/`\begin{aligned}` exclusion, cross-host
acceptance boundaries/weighting/uncertainty/stored-mismatch separation, and
rejection of uncalibrated screenshot pixels/ink bounds.

## Reproduction

Run from the repository root:

```sh
python3 scripts/baseline_diagnostics.py mathtype_ex --output target/baseline/intake.json \
  --summary tests/baseline/intake-summary.json
python3 scripts/baseline_corpus.py
python3 scripts/baseline_corpus.py --cases tests/baseline/controlled-cases.json \
  --output target/baseline/controlled
python3 scripts/baseline_corpus.py --cases tests/baseline/cases-historical-32.json \
  --output target/baseline/historical-32
target/baseline/pdf-env/bin/python scripts/baseline_wps.py
python3 scripts/baseline_bundle.py
python3 scripts/baseline_analyze.py sweep tests/baseline/position-sweep.json \
  --output target/baseline/sweep-dry-run.json
python3 scripts/baseline_analyze.py observations tests/baseline/annotated-observation.json \
  --output target/baseline/annotated-result.json
python3 scripts/baseline_analyze.py cross-host tests/baseline --reassess-supplied \
  --output tests/baseline/cross-host-acceptance.json
python3 -m unittest discover -s tests/python -p 'test_baseline*.py'
cargo test --locked --example baseline_export
```

For actual collection follow [the host checklist](HOST_COLLECTION.md), replacing
synthetic observation values and attaching hashed raw evidence. The observation
importer reads evidence files only to verify hashes; it does not execute them.
The sweep manifest contains exact requested values; no readback or saved XML is
invented from those requests.

## Verification

The final workspace fmt, Clippy with warnings denied, all-target tests and rustdoc
with warnings denied passed. The full Python suite (including the cross-host
acceptance, WPS core import, and multi-row exclusion tests) and WPS insertion
tests passed. Strict OpenSpec validation passed. Clean-copy verification
reproduced all six original DOCX inventories, all six reference PDF
page/text-origin inventories and regenerated normalized 28-row core corpus
measurements/preview hashes. The controlled Word reader reproduced both
historical 32-row PDF measurements, all matched probe vectors and screen
correspondence on clean copies of all 39 Word evidence files; see
[word verification](word-verification.json). The controlled WPS reader likewise
reproduced both 32-row PDF measurements (28 in-scope + 4 historical out-of-scope
matrix), all matched probe vectors, `0.0000pt` reopen drift, and screen
correspondence on clean copies of all 22 WPS evidence files; see
[wps verification](wps-verification.json). Source hashes stayed unchanged.
All 19 OpenSpec tasks are complete, with unavailable hosts (`wps-linux`,
controlled `native-mathtype`) and unsaved interactive checks explicitly labelled.

## Recommendation and remaining measurements

Keep production geometry, baseline coefficients and bridge responses unchanged;
retain the separately user-authorized common Word XML-position policy in WPS
(which the controlled 28-row WPS save/reopen bundle confirms stays within
`0.1633pt` baseline difference / `0.2270pt` max vector difference of Word across
12/24/48/72pt, well inside the project's `<=0.5pt` max / `<=0.25pt` median
limits). Before any future fitted production coefficient change, obtain
calibrated independent screen baselines and run host API position sweeps with
readback and saved XML. Multi-row matrices and `\begin{aligned}` systems of
equations do not need to be collected or gated for cross-host or MathType
baseline matching. The supplied MathType reference PDF exports are preserved as
supplementary evidence; they do not by themselves identify intrinsic frame depth
or replace the controlled corpus.

The report's fitted-coefficient conclusion remains explicitly inconclusive, not
a claim that any fitted coefficient is justified or that any unavailable host
(`wps-linux`, controlled `native-mathtype`) has passed.

## Screenshot order

- **Word (`word-screen-map.json`):** retains original paths and SHA-256 hashes.
  Filename capture times give chronological order and visible case labels
  confirm the page ids; the status-bar page indicator sometimes lags. Images
  1–31 map to pages 1–31. Image 32 (`15:51:45`) is an additional lower view of
  page 31, `integral-72pt`. Image 33 maps to page 32, historical `matrix-72pt`.
- **WPS (`wps-screen-map.json`):** retains original paths and SHA-256 hashes
  for 16 screenshots of `core_wps_repoened.docx` with Ruler and Gridlines
  enabled. Images 1–8 cover pages 1–8 (all 7 in-scope 12pt rows plus historical
  `matrix-12pt`, 183% zoom). Images 9–12 cover pages 25–28 (`simple-72pt` at
  183%, `descender-72pt` and `superscript-72pt` at 153%, `fraction-72pt` at
  123%). Image 13 (`06:33:51`) maps to page 30 (`radical-72pt`, status bar
  lagged at 29/32; page 29 `display-fraction-72pt` was not captured). Images
  14–15 map to page 31 (`integral-72pt` probe and lower companion views, 123%).
  Image 16 maps to page 32 (`matrix-72pt`, historical out-of-scope, 123%). No
  screenshot was renamed or modified; all original input hashes are preserved.

## Independent implementation and format provenance

The workflow reads observable user output and public format headers. WMF physical
sizes come from [MS-WMF META_PLACEABLE](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-wmf/828e1864-7fe7-42d8-ab0a-1de161b32f27):
raw bounds and units-per-inch, checksum validation, and exact point conversion.
EMF physical frames retain raw 0.01mm coordinates, as specified in the
[MS-EMF header example](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-emf/ae7e7437-cfe5-485e-84ea-c74b51b000be). OOXML half-point/twip/EMU units
and their raw properties are retained in the extraction output. Renderer depth
comes directly from EqnTide's own public rendering API and already includes padding.
The measured Word and WPS baselines are transported via matching public EMF
graphics points and the PDF coordinate/Form transform rules in
[Adobe PDF Reference, section 4.9](https://opensource.adobe.com/dc-acrobat-sdk-docs/pdfstandards/pdfreference1.6.pdf#page=349).
Only graphics records are interpreted; application-comment payloads are skipped.
Registration parameters describe output-coordinate transforms, not fitted
production baseline-offset coefficients.

No MathType source, template macros, decompiled code or internal algorithm is
used or redistributed. Generated OLE/EMF output comes from existing EqnTide APIs;
original user documents remain local read-only references. No new production
dependency or external application integration was introduced. Optional PDF
reference inspection uses the general-purpose pypdf 7.2.0 package in an isolated
diagnostic environment, pinned in `requirements.txt`; it reads public PDF output
structures and does not inspect MathType application code.
