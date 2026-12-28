# desktop-modal-dialogs Specification

## Purpose

Defines centered modal presentation, uniform layout and spacing, backdrop interaction boundaries, keyboard dismissal, full keyboard focus navigation across desktop modal dialogs (`Finish current equation` and `Custom matrix`), and Edit-vs-Insert baseline close confirmation gating.

## Requirements

### Requirement: Baseline-aware close confirmation for Edit vs Insert sessions
The desktop application SHALL track whether the initial/saved equation baseline began empty (`saved_empty`) alongside `saved_xml`, `saved_font`, and `saved_mode`, and SHALL display **Finish current equation** only when a batch job is running or the active state is dirty relative to that baseline. Empty Insert/standalone sessions returning to empty SHALL close without prompting, whereas modifying or clearing a pre-existing Edit equation SHALL prompt.

#### Scenario: Empty Insert or standalone equation closes without confirmation even when font size or target changes
- **WHEN** the editor opened with an empty baseline (`saved_empty == true`), no batch job is running, and both the **Equation canvas** and **LaTeX source** are empty (including after typing and deleting back to empty, or changing `font_pt` / `target`)
- **THEN** closing the window or resolving pending close/next skips **Finish current equation** and exits or cancels cleanly

#### Scenario: Deleting a pre-existing Edit equation still triggers Finish current equation
- **WHEN** the session opened with a pre-existing equation (`saved_empty == false`) and the user edits it or clears the **Equation canvas** and **LaTeX source** to empty
- **THEN** attempting to close or switch sessions displays **Finish current equation**

### Requirement: Centered modal presentation with non-dismissing backdrop
The **Finish current equation**, **Custom matrix**, and **Shortcut conflict** dialogs SHALL render using centered `egui::Modal` presentation with a full-viewport dimming backdrop, and clicking outside the dialog onto the backdrop SHALL keep the modal open without modifying application state.

#### Scenario: Finish current equation opens centered over a dimmed backdrop
- **WHEN** the user attempts to close the window or switch to a queued session while unsaved edits or an active batch job exist
- **THEN** **Finish current equation** renders centered in the viewport over a full-window dimming backdrop rather than in the top-left corner

#### Scenario: Clicking outside either modal onto the backdrop does nothing
- **WHEN** **Finish current equation** or **Custom matrix** is open and the user clicks on the darkened backdrop outside the modal frame
- **THEN** the modal remains open and no save, discard, insert, or cancel action is triggered

#### Scenario: Clicking outside Shortcut conflict onto the backdrop does nothing
- **WHEN** **Shortcut conflict** is open and the user clicks on the darkened backdrop outside the modal frame
- **THEN** the modal remains open and no replace, swap, or cancel action is triggered

### Requirement: Unified modal layout, uniform padding, and equal-height action buttons
Centered desktop modals SHALL render on a borderless `panel_bg` frame with uniform `20px` inner padding, `30px` (`BUTTON_HEIGHT`) action buttons with `>= 80px` minimum width and `16px × 6px` internal padding, `12px` horizontal button gaps, `12px` heading-to-body spacing, and `18px` vertical separation above the action row, preserving each modal's existing alignment.

#### Scenario: Finish current equation uses a centered heading without a redundant subtitle and equal-height buttons
- **WHEN** **Finish current equation** opens while no batch conversion is running
- **THEN** `"Finish current equation"` is centered horizontally inside a compact balanced borderless `panel_bg` modal frame (`>= 240px` inner width fitted cleanly to the button row) with uniform `20px` four-side padding, the descriptive subtitle `"Save your changes, discard them, or continue editing."` is omitted, `18px` vertical space separates the heading from the action row, and `Save`, `Discard`, and `Cancel` are horizontally centered and aligned vertically at `30px` height, `>= 80px` width, `16px × 6px` internal padding, and `12px` horizontal gaps

#### Scenario: Custom matrix uses a centered heading, spaced two-column grid, unified dropdown widths, and right-aligned actions
- **WHEN** **Custom matrix** opens
- **THEN** `"Custom matrix"` is centered horizontally inside a compact balanced borderless `panel_bg` modal frame (`>= 260px` inner width with uniform `20px` four-side padding), `12px` vertical space separates the heading from the grid, the label and control columns are separated by `32px` horizontal spacing with `Rows`, `Columns`, and the `156px`-wide `Delimiters` `ComboBox` (without an `Alignment` selector), and `Save` and `Cancel` are right-aligned below `18px` vertical spacing at `30px` height, `>= 80px` width, `16px × 6px` internal padding, and `12px` horizontal gap

#### Scenario: Shortcut conflict matches Custom matrix padding and button geometry
- **WHEN** **Shortcut conflict** opens
- **THEN** it renders centered inside a borderless `panel_bg` modal frame with uniform `20px` four-side padding, a centered heading followed by `12px` spacing and concise conflict details, and right-aligned action buttons below `18px` vertical spacing at `30px` height, `>= 80px` width, `16px × 6px` internal padding, and `12px` horizontal gaps

#### Scenario: Remove pinned formula and Batch outcome details share modal button geometry while keeping existing alignment
- **WHEN** **Remove pinned formula** or **Batch outcome details** opens
- **THEN** both render on the borderless `panel_bg` modal frame with `20px` inner padding, `18px` vertical spacing above the action row, and `30px`-tall, `>= 80px`-wide, `16px × 6px`-padded action buttons spaced `12px` apart, with **Remove pinned formula** keeping centered heading and centered actions (`Remove`, `Cancel`) and **Batch outcome details** keeping left-aligned heading and left-aligned actions (`Open folder`, `Close`)

### Requirement: Escape key cancels or continues editing cleanly
`Escape` SHALL cancel the active editor or shortcut modal non-destructively and restore its appropriate focus, unless busy save/cancel work or an inner dropdown prevents dismissal. Opening **Finish current equation** with `Escape` SHALL NOT dismiss it in the same frame.

#### Scenario: Escape respects modal focus destinations and dismissal exceptions
- **WHEN** the user presses `Escape` in **Finish current equation**, **Custom matrix**, **Shortcut conflict**, or on the **Equation canvas**
- **THEN** Pressing `Escape` while **Finish current equation**, **Custom matrix**, or **Shortcut conflict** is open SHALL dismiss the modal as a non-destructive cancel action and restore focus appropriately (`Equation canvas` / `LaTeX source` for editor modals, or the Settings shortcuts view for **Shortcut conflict**), except when an in-flight save/cancel request (`busy`) blocks dismissal or an inner dropdown popup (`ComboBox`) is currently open, and pressing `Escape` on the **Equation canvas** to open **Finish current equation** SHALL NOT immediately dismiss it on the same frame.

#### Scenario: Escape dismisses Finish current equation as Continue editing
- **WHEN** **Finish current equation** is open (either from clicking window close, switching sessions, or pressing `Escape` on a previous frame) and the user presses `Escape` while not `busy`
- **THEN** the pending close/next intent is cleared (matching the `Cancel` action), the equation remains intact for continued editing, and editor focus is restored

#### Scenario: Escape on Equation canvas opens Finish current equation without self-closing
- **WHEN** the equation has unsaved changes, the **Equation canvas** is focused, and the user presses `Escape`
- **THEN** **Finish current equation** opens and stays open until the user acts on it

#### Scenario: Escape closes Custom matrix unless a ComboBox dropdown is open
- **WHEN** **Custom matrix** is open with no dropdown popup open and the user presses `Escape`
- **THEN** **Custom matrix** closes without inserting a matrix and restores editor focus; if a `ComboBox` dropdown inside **Custom matrix** is open, `Escape` closes only the dropdown first

#### Scenario: Escape closes Shortcut conflict without changing shortcuts
- **WHEN** **Shortcut conflict** is open and the user presses `Escape`
- **THEN** **Shortcut conflict** closes without modifying any shortcut bindings

### Requirement: Initial primary-button focus and trapped keyboard navigation in modals
On opening a centered desktop modal, the application SHALL focus its default action button (highlighting it with `selected_bg` / `selected_fg`), trap `Tab` / `Shift+Tab` within enabled modal controls, move between horizontal action buttons with `ArrowLeft` / `ArrowRight`, and activate the focused button with `Enter` or `Space`.

#### Scenario: Modal primary focus follows the dialog and batch state
- **WHEN** **Finish current equation**, **Custom matrix**, **Shortcut conflict**, **Remove pinned formula**, or **Batch outcome details** opens or receives keyboard navigation
- **THEN** the desktop application focuses the default action button (`Save`, or `Stop batch` when a batch job is running; `Save` in **Custom matrix**; `Replace` or `Cancel` in **Shortcut conflict**; `Remove` in **Remove pinned formula**; `Close` in **Batch outcome details**), highlights whichever action button currently holds focus with `selected_bg` / `selected_fg`, traps `Tab` / `Shift+Tab` within enabled modal controls, moves focus horizontally across modal action buttons on `ArrowLeft` / `ArrowRight`, and activates the focused button on `Enter` or `Space`

#### Scenario: Finish current equation starts focused on Save and supports Tab, ArrowLeft/Right, and Enter
- **WHEN** **Finish current equation** opens with `Save`, `Discard`, and `Cancel` enabled
- **THEN** `Save` receives initial keyboard focus (rendered with `selected_bg` / `selected_fg`), `Tab` / `ArrowRight` and `Shift+Tab` / `ArrowLeft` cycle focus and the tinted highlight across `Save`, `Discard`, and `Cancel` without escaping behind the modal, and pressing `Enter` activates whichever button is currently focused

#### Scenario: Finish current equation focuses Stop batch while a batch conversion is running
- **WHEN** **Finish current equation** opens while `batch_running` is true and the equation action row is disabled
- **THEN** `Stop batch` receives initial focus (rendered with `selected_bg` / `selected_fg`) and `Tab` stays on `Stop batch` until the batch stops

#### Scenario: Custom matrix starts focused on Insert matrix and preserves DragValue/ComboBox arrow behavior
- **WHEN** **Custom matrix** opens
- **THEN** `Save` receives initial focus (rendered with `selected_bg` / `selected_fg`) so `Enter` inserts the configured matrix immediately and `ArrowLeft`/`ArrowRight` toggles focus and highlight between `Save` and `Cancel`, while `Tab`/`Shift+Tab` cycles across all enabled modal controls (`Rows`, `Columns`, `Delimiters`, `Save`, `Cancel`) and `ArrowLeft`/`ArrowRight` remain available to `DragValue` or an open `ComboBox` when those controls are active

#### Scenario: Shortcut conflict traps Tab and Arrow navigation across its action buttons
- **WHEN** **Shortcut conflict** opens
- **THEN** its default button (`Replace`, or `Cancel` for reserved system shortcuts) receives initial focus (rendered with `selected_bg` / `selected_fg`), `Tab`/`Shift+Tab` and `ArrowLeft`/`ArrowRight` cycle focus and highlight across the modal's enabled buttons (`Swap` when present, `Replace` when present, `Cancel`), and `Enter`/`Space` activates the focused button

### Requirement: Borderless focus-follows-accent dialog action buttons
Action buttons across all centered desktop modals SHALL render borderless (`Stroke::NONE` in every state) with neutral styling at rest and Settings-style tinted-accent styling (`selected_bg` / `selected_fg`) following keyboard focus, while non-dialog workspace buttons keep their existing primary and standard styles.

#### Scenario: Focused dialog action button highlights with Settings-style accent tint without borders
- **WHEN** any centered desktop modal (**Finish current equation**, **Custom matrix**, **Shortcut conflict**, **Remove pinned formula**, or **Batch outcome details**) opens or keyboard focus moves across its enabled action buttons (`Tab`, `Shift+Tab`, `ArrowLeft`, `ArrowRight`) in Light mode, Dark mode, or adaptive Image-background accent mode
- **THEN** the focused action button renders borderless with `selected_bg` fill and `selected_fg` text (shifting to `selected_hover_bg` when hovered or pressed), while unfocused enabled action buttons render borderless with neutral `control_bg` fill and `text_primary` text

#### Scenario: Hovering an unfocused dialog action button stays visually distinct from keyboard focus
- **WHEN** one modal action button holds keyboard focus and the user hovers the pointer over a different unfocused modal action button
- **THEN** the keyboard-focused button retains `selected_bg` / `selected_fg` and the hovered unfocused button transitions borderless to neutral `control_hover_bg` / `text_primary` without stealing keyboard focus

#### Scenario: Disabled dialog action buttons use muted borderless styling
- **WHEN** modal action buttons are disabled (such as `Save`, `Discard`, and `Cancel` in **Finish current equation** while a batch job is running)
- **THEN** the disabled buttons render borderless with `control_disabled_bg` fill and `text_disabled` text while the enabled focused button (`Stop batch`) renders with `selected_bg` / `selected_fg`

### Requirement: Standalone dialogs apply persisted settings sanitization and adaptive accent resolution
When launching standalone `eqntide-desktop --dialog` windows, the desktop application SHALL sanitize loaded `settings.json` values using the same validation rules as the main desktop window and resolve the active accent color consistently with main-window background accent preferences.

#### Scenario: Out-of-range or malformed persisted values are sanitized before rendering standalone dialog
- **WHEN** `settings.json` contains out-of-range opacity, invalid accent strings, or unrecognized enum values and `eqntide-desktop --dialog` opens
- **THEN** the dialog loads sanitized fallback settings matching the main application's validation rules and applies the active accent consistently without panicking
