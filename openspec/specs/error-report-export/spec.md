# error-report-export Specification

## Purpose

Automatically exports self-contained, human-readable, privacy-safe error report bundles whenever equation errors occur during Toggle TeX, Insert, Edit, or DOCX conversion across the desktop app, local HTTP bridge, and CLI.

## Requirements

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

### Requirement: Binary and file payloads are saved under payloads with collision-free names
When a failing equation carries a binary or file-backed payload (such as OLE `.bin`, EMF `.emf`, or WMF `.wmf`), the exporter SHALL write the payload into a `payloads/` subdirectory inside the bundle folder, deduplicate colliding filenames with numeric suffixes (such as `ole.bin`, `ole_2.bin`), and reference each saved file via a relative path in the Markdown report.

#### Scenario: Duplicate OLE payload filenames within one bundle are deduplicated
- **WHEN** two failing equations in the same action or batch run both supply an `ole.bin` (or `oleObject1.bin`) binary payload
- **THEN** the exporter writes `payloads/ole.bin` and `payloads/ole_2.bin` (or `payloads/oleObject1.bin` and `payloads/oleObject1_2.bin`) inside the bundle folder
- **AND** the Markdown report links each numbered error entry to its exact saved payload path

#### Scenario: Text-only failures omit empty payloads subdirectory
- **WHEN** all errors in a bundle have only short text payloads (such as LaTeX or MathML) written inline in the Markdown report
- **THEN** the bundle contains `<folder-name>.md` without creating an empty `payloads/` directory

### Requirement: Error report directory is shared across Desktop, Bridge, and CLI with override support
Desktop, Bridge and CLI SHALL use `error_report_dir` from `settings.<version>.json`. If that file is absent, they SHALL read the highest-SemVer `settings.<ver>.json` or legacy `settings.json` without modifying it. Unset or invalid values SHALL default to `<data_local_dir>/error-reports`. The CLI `--error-report-dir <DIR>` flag SHALL override this resolution for that invocation without changing preferences.

#### Scenario: CLI and bridge honor the folder configured in Desktop settings
- **WHEN** the user configures a custom `error_report_dir` in Desktop settings and runs `eqntide-cli` or `eqntide-cli --server`
- **THEN** error bundles are written inside that configured directory

#### Scenario: CLI and bridge fall back to newest prior versioned settings before first Desktop launch
- **WHEN** version `<V>` is installed over an older version whose `settings.<older>.json` (or legacy `settings.json`) configures a valid `error_report_dir`, and `eqntide-cli` or `eqntide-cli --server` runs before Desktop creates `settings.<V>.json`
- **THEN** the exporter reads `error_report_dir` from the highest SemVer existing settings file without modifying or renaming files in the configuration directory

#### Scenario: CLI flag overrides persisted export directory
- **WHEN** the user invokes `eqntide-cli --error-report-dir /custom/dir input.docx` and an error occurs
- **THEN** the bundle is written under `/custom/dir` without modifying any persisted settings file

### Requirement: Retention policy caps EqnTide bundles at 50 without touching unrelated files
After creating a new bundle in the export directory, the exporter SHALL retain at most 50 `eqntide-error_*` directories by removing the oldest EqnTide-owned bundles first, and SHALL NEVER modify or delete unrelated files or folders in that directory.

#### Scenario: Creating the 51st bundle prunes only the oldest EqnTide bundle
- **WHEN** the export directory already contains 50 `eqntide-error_*` folders plus unrelated user files and a new error bundle is created
- **THEN** the oldest `eqntide-error_*` folder is removed so 50 EqnTide bundles remain
- **AND** all unrelated user files and folders remain untouched

### Requirement: Error reports redact personal information and write atomically
Error report Markdown files and payloads SHALL exclude personal filesystem paths containing user directories (recording only document basenames), usernames, hostnames, bridge authentication tokens, and desktop single-instance IPC secrets, and report writes SHALL use atomic sibling temporary files inside the bundle directory so concurrent or interrupted writes never corrupt reports.

#### Scenario: Document paths and secrets are redacted from exported Markdown
- **WHEN** an error occurs while converting `/home/alice/private/exam.docx` or handling an authenticated bridge request
- **THEN** the exported `.md` file records only `exam.docx` (never `/home/alice/...`) and contains no `X-EqnTide-Token` value or OS username

#### Scenario: Desktop IPC secret is redacted from exported Markdown
- **WHEN** `eqntide-desktop` records an editor or URI diagnostic error while holding an active `ipc.secret` value
- **THEN** the exported `.md` file and inline text payloads MUST scrub any occurrence of the `ipc.secret` token to `<REDACTED>`

### Requirement: CLI and Desktop surface saved report locations when errors occur
When an error report bundle is written, `eqntide-cli` SHALL print the saved bundle path to stderr and `eqntide-desktop` SHALL surface a concise status notification indicating that an error report was saved.

#### Scenario: CLI prints saved bundle location on conversion failure
- **WHEN** `eqntide-cli` fails to convert one or more equations and writes a report bundle
- **THEN** stderr includes a line stating the saved error report bundle path
