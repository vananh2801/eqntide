# Spec Delta

## REMOVED Requirements

### Requirement: Per-action error report bundles group failures into named folders
**Reason**: Legacy `upgrade` operations are retired and unified into smart **To OMML** and **To Modern MathType** DOCX conversion targets, so the legacy upgrade exclusion scenario no longer applies.
**Migration**: All DOCX conversion failures (from OMML, legacy Equation Editor / metafile, and existing MathType sources) are now grouped under the replacement requirement `Per-action error report bundles group all conversion failures into named folders`.

## ADDED Requirements

### Requirement: Per-action error report bundles group all conversion failures into named folders
When one or more errors occur during Toggle TeX, Insert, Edit, or DOCX conversion (**To OMML** or **To Modern MathType**) via `eqntide-desktop`, the local bridge, or `eqntide-cli`, the system SHALL create one bundle folder named `eqntide-error_<YYYYMMDD_HHMMSS>_<operation>/` containing a Markdown report `<folder-name>.md`, grouping all failures from the same user action, editor session, or CLI/batch run into that single bundle regardless of equation source format.

#### Scenario: Multiple Toggle TeX failures from one click append to one bundle
- **WHEN** a user invokes Toggle TeX once and two formulas fail within that action (`action_id`)
- **THEN** the exporter creates a single `eqntide-error_<YYYYMMDD_HHMMSS>_toggle-tex/` directory containing `<folder-name>.md` with both errors recorded sequentially

#### Scenario: Insert and Edit session failures group by session ID
- **WHEN** an Office session fails during open, render, update, or client-side insertion
- **THEN** all errors for that session are written to one `eqntide-error_<YYYYMMDD_HHMMSS>_insert/` or `eqntide-error_<YYYYMMDD_HHMMSS>_edit/` bundle

#### Scenario: CLI and Desktop Batch DOCX conversions group all equation failures per run
- **WHEN** a CLI or Desktop Batch run targeting **To OMML** or **To Modern MathType** encounters equation or document errors (from OMML, legacy OLE/metafile, or existing MathType sources)
- **THEN** all errors from that run are recorded in one `eqntide-error_<YYYYMMDD_HHMMSS>_convert-omml/` or `eqntide-error_<YYYYMMDD_HHMMSS>_convert-mathtype/` bundle

#### Scenario: Successful runs create no error report bundle
- **WHEN** Toggle TeX, Insert, Edit, or DOCX conversion completes with zero errors
- **THEN** the exporter creates no report folder on disk
