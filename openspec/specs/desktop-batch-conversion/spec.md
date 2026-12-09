# desktop-batch-conversion Specification

## Purpose

Enables the desktop application's Batch DOCX tab to recursively discover and convert `.docx` files across folders and subfolders while preserving the original directory hierarchy.

## Requirements

### Requirement: Folder selection and recursive DOCX discovery
The desktop **Batch DOCX** tab SHALL accept folders via the **Add folder…** picker, recursively queuing all `.docx` files inside while skipping Word temporary lock files (`~$*`) and hidden entries (`.*`), and SHALL display the queued list frame only when at least one file is queued.

#### Scenario: Picking or dropping a folder queues nested DOCX files and skips ignored entries
- **WHEN** the user picks a folder containing root `.docx` files, nested subfolders with `.docx` files, and a `~$temp.docx` lock file
- **THEN** all non-hidden `.docx` files across the folder and its subfolders are queued in deterministic order while `~$temp.docx` and hidden entries are excluded

#### Scenario: Adding individual files continues to work alongside folders
- **WHEN** the user adds individual `.docx` files via **Add DOCX files…**
- **THEN** those individual files are queued without duplicates alongside any folder-derived entries

### Requirement: Sibling timestamped folder output preserving hierarchy
When overwrite is disabled, files queued from a folder SHALL be written into a sibling directory named `<folder>_<target>_<time>/` preserving each file's relative path inside the source folder, while standalone files continue saving beside each input.

#### Scenario: Folder batch conversion mirrors subfolder structure into sibling timestamped directory
- **WHEN** the user converts a queued folder `docs` with target `omml` and overwrite disabled
- **THEN** the converted documents are written under a sibling directory named `docs_omml_<time>/` with each file at its original relative path and missing subdirectories created automatically

#### Scenario: Overwrite mode updates folder files in place
- **WHEN** the user enables overwrite and converts a queued folder
- **THEN** each converted `.docx` file replaces its original source file in place rather than creating `<folder>_<target>_<time>/`

### Requirement: Structured batch toolbar and consistent control states
The desktop **Batch DOCX** view SHALL place file/folder additions in a top toolbar, selection actions right-aligned in the same input card, and conversion options and actions in a fixed footer. The input card SHALL show `Select all`, `Deselect all`, and `Clear all` in that left-to-right order, with `Clear all` immediately right of `Deselect all`. There SHALL be no global output-folder button, and unavailable controls SHALL use consistent disabled styling.

#### Scenario: Empty queue shows consistent disabled states
- **WHEN** the **Batch DOCX** view has no queued documents
- **THEN** `Select all`, `Deselect all`, `Clear all`, and `Convert 0 files` are disabled with consistent disabled styling
- **AND** `Add DOCX files…` and `Add folder…` remain enabled in the top toolbar, while target, font size, and overwrite controls appear in the footer

#### Scenario: Multiple additive additions across different locations
- **WHEN** the user invokes `Add DOCX files…` or `Add folder…` multiple times across different directories or drives
- **THEN** newly discovered `.docx` files are appended without duplicates alongside existing entries while retaining each folder item's own `source_root` for sibling output generation

#### Scenario: Active run enables stop and disables editing controls
- **WHEN** a batch conversion is running
- **THEN** `Stop` replaces the idle conversion action in the footer
- **AND** input additions, `Clear all`, selection changes, target selection, font size, and overwrite controls remain disabled until the run finishes
- **AND** expanding folders and viewing available result details remain possible without altering the scheduled subset

#### Scenario: Queue management actions remain adjacent and ordered
- **WHEN** the user views an empty or populated queue
- **THEN** `Select all`, `Deselect all`, and `Clear all` appear together on the right of the input card in that order
- **AND** `Clear list` is absent and the add-file/folder actions remain on the left of that same card

### Requirement: Selected-only conversion execution
Clicking **Convert N files** SHALL capture and convert only the shared selected subset, track progress over that subset, and update only its row outcomes and output actions. The idle action SHALL display the current selected count and SHALL be disabled when that count is zero.

#### Scenario: Converting a subset of checked files
- **WHEN** the user unchecks several files and clicks **Convert N files** in the folder tree
- **THEN** only checked files are scheduled, progress uses that captured file count, and unselected documents are not converted or modified
- **AND** expanding or collapsing folders during execution does not change that subset

#### Scenario: Starting another run replaces outcomes only for scheduled rows
- **WHEN** the user starts another run with a different selected subset
- **THEN** scheduled rows become waiting and their stale output actions are cleared
- **AND** unselected rows retain their previous outcomes and output actions

### Requirement: Isolated sequential-file batch worker with multi-core per-document conversion and cooperative stop
The desktop **Batch DOCX** runner SHALL process selected `.docx` files one file at a time inside an isolated headless worker subprocess (`--batch-worker`) that uses multi-core parallelism within each document and exits upon completion or cancellation so the operating system reclaims worker memory immediately, while honoring **`Stop`** cooperatively without corrupting source files or leaving temporary artifacts behind.

#### Scenario: Multiple queued files convert one-by-one with multi-core per-file throughput and reclaimable memory
- **WHEN** multiple `.docx` files are selected and the user clicks **Convert**
- **THEN** the worker subprocess processes each selected file sequentially (parallelizing equations and ZIP packaging inside each file), reports per-row progress and output metadata as each file finishes, and exits after completion so memory is returned to the operating system

#### Scenario: Clicking Stop halts remaining queued files safely
- **WHEN** a batch conversion is active and the user clicks **`Stop`**
- **THEN** the worker subprocess receives the cancellation signal, stops claiming unstarted files from the queue, discards any incomplete temporary output without modifying untouched source files, and exits cleanly so the UI marks unstarted rows stopped and re-enables editing controls

### Requirement: Smart two-target conversion selector
The desktop **Batch DOCX** target selector SHALL present exactly two smart target options — **`To OMML`** (`"omml"`) and **`To Modern MathType`** (`"mathtype"`) — without separate legacy-upgrade entries, and SHALL clamp any out-of-range persisted `batch_target` index safely back to the default target (`0`).

#### Scenario: Batch target dropdown displays only the two smart targets
- **WHEN** the user opens the target selector in the **Batch DOCX** tab
- **THEN** the dropdown lists **`To OMML`** and **`To Modern MathType`** as its only options

#### Scenario: Selecting a smart target converts mixed documents and uses canonical output naming
- **WHEN** the user selects **`To Modern MathType`** or **`To OMML`** and converts queued files or folders with overwrite disabled
- **THEN** all convertible source equation forms in each document (OMML, legacy Equation Editor / WMF, and existing MathType as applicable to the target) are converted in one run, and output folders/files use the canonical `mathtype` or `omml` target suffix

### Requirement: Independent Batch DOCX font size control with Auto default
The desktop **Batch DOCX** tab SHALL decouple batch conversion sizing from the Equation Editor's `font_pt` setting by providing a dedicated, persisted batch font size control defaulting to **`Auto`** (contextual per-equation sizing from each `.docx` document) with an optional **`Fixed`** point size override active for both **To OMML** and **To Modern MathType** runs.

#### Scenario: Changing Equation Editor font size does not affect Batch DOCX Auto sizing
- **WHEN** the user sets the Equation Editor footer font size to `72 pt` and runs Batch DOCX with **To Modern MathType** or **To OMML** while batch font size is **`Auto`**
- **THEN** the batch runner passes `font_pt: None` (Auto) rather than `72 pt`, so equations match each document's contextual font size

#### Scenario: User chooses a fixed Batch DOCX font size override
- **WHEN** the user switches Batch DOCX font size to **`Fixed`** (`14 pt`) and runs **To Modern MathType** or **To OMML**
- **THEN** the batch runner passes `font_pt: Some(14.0)`, persists the preference across restarts, and leaves the Equation Editor's `font_pt` unchanged

### Requirement: Single folder tree with non-destructive selection
Batch DOCX SHALL display queued documents only as a folder tree, with standalone inputs grouped under Individual files. Folders/Files switches and a flat-list presentation SHALL be absent. New inputs SHALL default selected; unchecking SHALL retain rows and results. Tri-state folder checkboxes SHALL derive from and update all descendant selections, including collapsed descendants.

#### Scenario: Mixed inputs use one hierarchical queue
- **WHEN** the user adds folders, nested documents, and standalone files
- **THEN** the queue displays their hierarchy and an Individual files group without any presentation controls
- **AND** additive imports preserve existing selections and results while selecting new inputs

#### Scenario: Folder and global selection include collapsed descendants
- **WHEN** the user toggles a folder checkbox or invokes Select all or Deselect all
- **THEN** every affected document selection updates, including collapsed descendants, without removing rows or recorded results

#### Scenario: Clearing resets transient state without deleting documents
- **WHEN** the user invokes Clear all while idle
- **THEN** entries, outcomes, output metadata, collapse state, summary, and transient status text are cleared
- **AND** source/output/report files and batch option preferences remain intact

### Requirement: Folder-tree output directory actions
After an output is produced, Batch DOCX SHALL show Open folder on the corresponding root/subfolder rows and standalone file rows. Folder-derived document rows and the Individual files header SHALL omit redundant output actions. No global output-folder action SHALL appear.

#### Scenario: Folder and standalone outputs have appropriate actions
- **WHEN** docs/intro.docx, docs/chapter1/lesson.docx, and standalone note.docx produce outputs
- **THEN** docs and chapter1 rows open their corresponding output directories, and note.docx opens its immediate output directory
- **AND** intro.docx, lesson.docx, and the Individual files header have no redundant Open folder action

### Requirement: Compact row outcomes with accessible details
Batch rows SHALL reserve readable space for document names and present concise outcome labels rather than unrestricted log text. Full paths, outcome counts, output paths, and error messages SHALL remain available through contextual details accessible by pointer and keyboard. Partial conversion errors SHALL be distinguishable from clean completion.

#### Scenario: Long error text does not displace the filename
- **WHEN** a document has a long name or a lengthy conversion failure
- **THEN** the name and compact status occupy bounded areas without horizontal overflow
- **AND** a keyboard-accessible **Details** action reveals the complete diagnostic in a bounded scrollable surface, while the full source path is available on hover and in details

#### Scenario: Successful output contains equation errors
- **WHEN** a document produces an output but reports equation conversion errors
- **THEN** its row shows **Completed with errors**, rather than clean **Completed**, and details preserve the converted, skipped, and error counts
- **AND** the applicable output-folder action remains available

### Requirement: Retained batch statistics in the status bar
Batch DOCX SHALL omit selected-count labels and a progress bar. Equation found, converted, skipped, and error counts and separate document-failure counts SHALL appear left-aligned in the status bar content area. These statistics SHALL come from retained batch state and reappear when returning from other tabs, independently of transient messages. Clear all SHALL reset them and clear transient status text so previous finished/stopped messages do not reappear.

#### Scenario: Mixed document outcomes use explicit units
- **WHEN** a batch has produced five converted equations and one whole-document failure
- **THEN** the status bar reports five converted equations and one separate document failure, with no progress bar or selected-count labels

#### Scenario: Switching tabs preserves the batch summary
- **WHEN** the user switches from Batch DOCX to Editor, Settings, or About, receives a different status message, and returns to Batch DOCX
- **THEN** the batch statistics reappear unchanged in the left-aligned status bar content area

#### Scenario: No conversion has started
- **WHEN** there is no current or previous run
- **THEN** no batch summary or progress bar appears

### Requirement: Visible cooperative cancellation state
After **Stop** is activated, Batch DOCX SHALL immediately show **Stopping…**, prevent repeated stop requests, and keep editing controls disabled until the worker finishes. Processed outcomes SHALL remain visible and scheduled documents without a completed outcome SHALL become **Stopped** when cancellation completes.

#### Scenario: Stop waits for worker completion
- **WHEN** the user clicks **Stop** during a run
- **THEN** the footer displays disabled **Stopping…** while the worker performs cooperative cleanup
- **AND** only after completion does the idle conversion action return and editing become available, with completed results preserved and unfinished scheduled rows marked **Stopped**
