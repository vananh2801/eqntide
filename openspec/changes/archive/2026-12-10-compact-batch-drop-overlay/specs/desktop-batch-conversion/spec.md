# Spec Delta

## MODIFIED Requirements

### Requirement: Folder selection and recursive DOCX discovery
The desktop **Batch DOCX** tab SHALL accept folders via the **Add folder…** picker or a drop inside the toolbar-and-queue workspace, recursively queuing all `.docx` files inside while skipping Word temporary lock files (`~$*`) and hidden entries (`.*`), and SHALL display the queued list frame only when at least one file is queued.

#### Scenario: Picking or dropping a folder queues nested DOCX files and skips ignored entries
- **WHEN** the user picks or drops inside the toolbar-and-queue workspace a folder containing root `.docx` files, nested subfolders with `.docx` files, and a `~$temp.docx` lock file
- **THEN** all non-hidden `.docx` files across the folder and its subfolders are queued in deterministic order while `~$temp.docx` and hidden entries are excluded

#### Scenario: Adding individual files continues to work alongside folders
- **WHEN** the user adds individual `.docx` files via **Add files…**
- **THEN** those individual files are queued without duplicates alongside any folder-derived entries

### Requirement: Structured batch toolbar and consistent control states
The desktop **Batch DOCX** view SHALL place file/folder additions in a top toolbar, selection actions right-aligned in the same input card, and conversion options and actions in a fixed footer. The input card SHALL show `Select all`, `Deselect all`, and `Clear all` in that left-to-right order, with `Clear all` immediately right of `Deselect all`. There SHALL be no global output-folder button, and unavailable controls SHALL use consistent disabled styling.

#### Scenario: Empty queue shows consistent disabled states
- **WHEN** the **Batch DOCX** view has no queued documents and no external drag is active
- **THEN** `Select all`, `Deselect all`, `Clear all`, and `Convert 0 files` are disabled with consistent disabled styling
- **AND** `Add files…` and `Add folder…` remain enabled in the top toolbar, while target, font size, and overwrite controls appear in the footer

#### Scenario: Multiple additive additions across different locations
- **WHEN** the user invokes `Add files…` or `Add folder…` multiple times across different directories or drives
- **THEN** newly discovered `.docx` files are appended without duplicates alongside existing entries while retaining each folder item's own `source_root` for sibling output generation

#### Scenario: Active run enables stop and disables editing controls
- **WHEN** a batch conversion is running
- **THEN** `Stop` replaces the idle conversion action in the footer
- **AND** input additions, `Clear all`, selection changes, target selection, font size, and overwrite controls remain disabled until the run finishes
- **AND** expanding folders and viewing available result details remain possible without altering the scheduled subset

#### Scenario: Queue management actions remain adjacent and ordered
- **WHEN** the user views an empty or populated queue without an active external drag
- **THEN** `Select all`, `Deselect all`, and `Clear all` appear together on the right of the input card in that order
- **AND** `Clear list` is absent and the add-file/folder actions remain on the left of that same card

## ADDED Requirements

### Requirement: Window-wide drag discovery with workspace-only drop acceptance
While Batch DOCX accepts input, an external file/folder drag entering any part of the window SHALL immediately reveal guidance over the toolbar-and-queue workspace. Only drops inside this workspace SHALL import paths. Back, footer, status bar, and outer margins SHALL remain outside the target. Drops without a reliable current position SHALL leave the queue unchanged.

#### Scenario: Entering over excluded window space reveals the destination
- **WHEN** an external file or folder drag enters over Back, footer, status bar, or an outer margin while Batch DOCX accepts input
- **THEN** the workspace overlay appears on the next rendered frame without requiring pointer entry into the workspace or a hover delay
- **AND** no paths are imported during hovering

#### Scenario: Mixed file and folder drop inside the workspace
- **WHEN** multiple files and folders are dropped over the toolbar, list rows, list scrollbar, or the gap between toolbar and list
- **THEN** their eligible DOCX files are added through the same recursive discovery, ignored-entry filtering, duplicate handling, and source-root rules as picker additions
- **AND** existing selections and results are retained while new entries are selected
- **AND** non-DOCX files are ignored and an empty folder or scan failure uses the existing import feedback

#### Scenario: Native Wayland keeps its backend and clipboard
- **WHEN** files or folders are dragged from a file manager into Batch DOCX on a native Wayland session
- **THEN** guidance, current target feedback, and workspace-only acceptance behave as on other supported desktop sessions without switching to XWayland
- **AND** existing clipboard and primary selection operations remain available

#### Scenario: Empty queue retains the complete drop target
- **WHEN** the queue is empty and files or folders are dropped in the blank workspace below the toolbar
- **THEN** eligible DOCX files are imported just as they would be from a drop over a populated list
- **AND** the target extends to the same lower boundary above the footer in empty and populated states at the same viewport size

#### Scenario: Dropping outside the workspace is ignored
- **WHEN** files or folders are dropped over Back, footer, status bar, or an outer margin
- **THEN** the queue and existing import feedback remain unchanged
- **AND** a prior pointer visit to the workspace does not cause that outside drop to be accepted

#### Scenario: Missing current drop position does not use stale coordinates
- **WHEN** a drop arrives without a reliable current pointer location
- **THEN** no paths are imported even if the last stored pointer position was inside the workspace

### Requirement: Transient and guarded batch drag lifecycle
The application SHALL hide drag guidance after dropping, cancellation, window exit, or leaving Batch DOCX. It SHALL suppress guidance and reject drops while conversion is running or stopping, or while a modal or blocking operation disables the workspace. Each accepted native drop SHALL import its paths once without replay on subsequent frames or tabs.

#### Scenario: Leaving the workspace retains window-level guidance
- **WHEN** a drag moves from the workspace to Back, footer, status bar, or an outer margin in the same window
- **THEN** the overlay remains visible in its guidance state and the workspace is no longer shown as ready to receive the drop

#### Scenario: Ending a drag restores the toolbar
- **WHEN** a drag is cancelled, leaves the window, or finishes with an accepted or rejected drop
- **THEN** the overlay disappears and the regular toolbar returns
- **AND** the next frame does not repeat an accepted import

#### Scenario: Disabled workspace does not invite imports
- **WHEN** a drag enters or drops during a running or stopping conversion, an open modal, or a blocking operation
- **THEN** no overlay invitation appears and no paths are imported
- **AND** a drop rejected during that state is not replayed when the workspace becomes available

#### Scenario: Other tabs do not accept batch drops
- **WHEN** files are dragged or dropped while Editor, Settings, or About is active
- **THEN** no batch overlay appears and the batch queue is unchanged
- **AND** later opening Batch DOCX does not replay the rejected drop
