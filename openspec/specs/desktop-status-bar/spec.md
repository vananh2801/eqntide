# desktop-status-bar Specification

## Purpose

Defines the idle-quiet message policy, static indicator presentation without spinner animation, noise filtering, concise session notice, and automatic stale-status clearing behavior for the desktop application's bottom status bar.

## Requirements

### Requirement: Quiet idle status bar without onboarding hints or spinner animation
The desktop application SHALL retain a vertically centered `40px` status bar with empty initial text and a static accent-colored bridge readiness circle. It SHALL show background-import progress, omit spinners and routine hints or confirmations, and keep status text in standard primary or error colors.

#### Scenario: Status bar appearance remains quiet during idle and busy states
- **WHEN** the desktop status bar renders at startup, during editing, during a busy operation, or during background-image import
- **THEN** The desktop application SHALL preserve the `40px` bottom status bar height, initialize the status message to empty, vertically center all status bar items (the sidebar label toggle, view navigation buttons, readiness dot, other buttons, and text), render the bridge readiness indicator as a static vector circle (filled when connected, stroked when disconnected) colored with the active theme accent color without a spinner or `"Working…"` prefix when `self.busy` is true, display `"Importing background image…"` in the status bar while a background image import is running (`self.background_importing`), and SHALL NOT display persistent onboarding hints or routine editing confirmations, while keeping status message text in standard primary or error colors.

#### Scenario: Launching desktop application in standalone mode shows no status message
- **WHEN** the desktop application launches without an active Office session, error, background import, or compatibility warning
- **THEN** the bottom status bar renders at `40px` height with the four navigation controls followed by the vertically centered accent-colored vector bridge readiness circle (and `Retry` if disconnected) and empty message text

#### Scenario: Bridge readiness circle tracks the active theme or background accent color
- **WHEN** the active theme accent changes (between Light mode, Dark mode, default Ayu accent, or an image-derived adaptive accent)
- **THEN** the status bar bridge readiness circle renders in that active accent color while any status text continues using standard primary or error foreground colors

#### Scenario: Background image import progress displays in the status bar
- **WHEN** a custom background image import is in progress (`self.background_importing` is true)
- **THEN** the bottom status bar displays `"Importing background image…"` without rendering importing status text inside Settings

#### Scenario: Asynchronous busy operations do not render a spinner animation
- **WHEN** `self.busy` is true (such as loading an Office session, saving `.mathml`, or returning/canceling a session)
- **THEN** the status bar displays no `ui.spinner()` animation or `"Working…"` prefix, leaving the normal static vector bridge readiness circle in place

#### Scenario: Committing or canceling inline LaTeX commands or inserting custom matrices leaves status empty
- **WHEN** the user commits a valid `\command`, cancels the command popup with `Esc`, or inserts a custom matrix from the matrix dialog without errors or target warnings
- **THEN** `self.status` remains empty rather than displaying `"Inserted LaTeX command."`, `"Canceled LaTeX command."`, or `"Inserted R × C matrix."`

#### Scenario: Status text and readiness dot share the vertical centerline
- **WHEN** the status bar displays any status message, `LaTeX error: ...`, `Warning: ...`, `"Importing background image…"`, or compact button (`Retry`, `Next session`) alongside the bridge readiness dot
- **THEN** the vector dot, compact buttons, and text label are vertically centered within the `40px` status bar

### Requirement: Automatic clearing of stale status messages on subsequent edits
When the user modifies the equation, edits `LaTeX source`, loads a new equation, opens an inline `\command` buffer, or edits/cancels/dismisses an active command buffer after an invalid command error, the desktop application SHALL clear any prior `self.status` message so transient notices or resolved/canceled errors do not persist.

#### Scenario: Editing the equation clears a prior save or validation notice
- **WHEN** `self.status` holds a prior message such as `"Saved."`, `"Wait for valid LaTeX before saving."`, or `"Place the caret inside a matrix first."` and the user types on the Equation Canvas, clicks a palette item, or edits `LaTeX source`
- **THEN** `self.status` is cleared immediately upon the edit

#### Scenario: Editing, backspacing out of, or canceling the command popup clears its prior invalid-command error from status
- **WHEN** `commit_command` fails (e.g. `\text` followed by `Enter`) and sets `command_error` / `status`, and the user then presses `Backspace` (including backspacing until the popup closes), presses `Esc`, types/edits in the popup, or clicks away from the popup
- **THEN** both `command_error` and the matching `self.status` error message clear immediately so no stale plain-text error remains in the status bar

#### Scenario: Loading an Office session displays concise session context after load
- **WHEN** the desktop application activates an Office editing session
- **THEN** the status bar displays `"Office session — Save to return"`, and clears that notice once the user begins editing the equation

### Requirement: Preservation of actionable errors, warnings, and major outcomes
Streamlining status messages SHALL preserve actionable diagnostics, active-target compatibility warnings, progress, validation failures, operational errors, and final outcomes. The readiness dot SHALL remain unchanged, and MathType output SHALL suppress OMML-only warnings.

#### Scenario: Status simplification retains actionable messages and outcome text
- **WHEN** an error, compatibility warning, active progress state, blocking validation, operational failure, or final outcome is available for display
- **THEN** Streamlining idle and routine messages SHALL preserve `LaTeX error: ...` diagnostics, compatibility `Warning: ...` banners for the active output target, active progress states (`"Updating equation…"`, `"Returning the result to Office…"`), blocking save/matrix validation messages, operational I/O or bridge errors, and final outcomes (`"Saved."`, `"Batch finished."`, `"Batch stopped."`), while keeping the accent-colored bridge readiness dot unchanged and suppressing cross-target OMML warnings when `MathType` is the active target.

#### Scenario: Actionable errors and compatibility warnings remain visible until resolved
- **WHEN** an invalid LaTeX input, unsupported construct for the active output target (`OMML` when `OMML` is active, or `MathType` when `MathType` is active), blocked save attempt, or session/bridge failure occurs
- **THEN** the status bar continues to display the corresponding error, warning, or blocking reason according to the existing priority order

#### Scenario: MathType target suppresses OMML-only compatibility warnings
- **WHEN** `MathType` is the active output target and the equation is supported by MathType but contains a construct not supported in OMML
- **THEN** the status bar does not display an OMML compatibility warning such as `"Warning: ... is not supported in OMML (MathType target active)."`

### Requirement: Global status bar navigation
The status bar SHALL start with a sidebar label toggle followed by icon-only Batch DOCX, Settings, and About buttons, then the readiness dot and existing messages. Vertical dividers SHALL separate the first button from the view group and the view group from the readiness dot. The four buttons SHALL use transparent idle fills and hover feedback, with the active secondary view styled like the selected MathType or OMML output target.

#### Scenario: Global navigation controls have consistent geometry
- **WHEN** the application renders any view in Light or Dark mode
- **THEN** the four buttons use `28 x 28`-pixel rounded-square backgrounds with `6`-pixel corner radii, `6`-pixel padding, `16 x 16` icons, `4`-pixel gaps, and a shared vertical centerline with the dot and messages inside the `40`-pixel status bar
- **AND** both vertical group dividers are `20` pixels tall and vertically centered
- **AND** the layout gap after the final divider and before the readiness indicator is `8` pixels
- **AND** each icon button exposes an action tooltip and accessible name

#### Scenario: Navigation switches views and highlights the current view
- **WHEN** the user clicks Batch DOCX, Settings, or About from the editor or another secondary view
- **THEN** the corresponding view opens with its button highlighted using the output target selection fill and foreground colors
- **AND** the Back button returns to the editor with the unsaved equation and LaTeX source preserved

#### Scenario: Busy operations and modals block navigation
- **WHEN** a busy operation or modal disables workspace navigation
- **THEN** the four navigation controls become disabled

#### Scenario: Dirty LaTeX drafts retain navigation access
- **WHEN** the editor contains an unparsed LaTeX draft and is otherwise interactive
- **THEN** the four status navigation controls remain enabled while Undo and Redo remain disabled

### Requirement: Sidebar label visibility toggle
In the editor, the first status bar button SHALL switch the sidebar between labeled and icon-only modes. In the editor it SHALL show `layout-sidebar-left-collapse` when labels are visible and `layout-sidebar-left-expand` when labels are hidden. In secondary views it SHALL show `pencil` and return to the editor using the Back action. Each mode SHALL expose an action tooltip.

#### Scenario: Toggling labels preserves the editor state
- **WHEN** the user activates the sidebar toggle in the editor
- **THEN** the sidebar switches mode immediately and restores keyboard focus to the active editor surface while preserving the selected category and equation

#### Scenario: Pencil returns from a secondary view
- **WHEN** the user activates the pencil button in Batch DOCX, Settings, or About
- **THEN** the equation editor opens with the configured startup focus, preserving the selected sidebar mode and unsaved equation
