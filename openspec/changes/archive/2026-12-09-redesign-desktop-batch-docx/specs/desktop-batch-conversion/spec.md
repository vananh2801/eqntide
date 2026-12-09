# Spec Delta

## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: Dual-mode non-destructive file selection
**Reason**: One folder tree covers both folder and standalone inputs without a presentation switch.
**Migration**: Use the tree's per-file and tri-state folder checkboxes; standalone documents appear under Individual files.

### Requirement: Per-row output and root folder actions
**Reason**: Output actions no longer vary by presentation mode.
**Migration**: Use Open folder on converted root/subfolder rows and standalone file rows.

## ADDED Requirements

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
