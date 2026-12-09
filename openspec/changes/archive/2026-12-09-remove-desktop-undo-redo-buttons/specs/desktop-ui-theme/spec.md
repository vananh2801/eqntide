# Spec Delta

## ADDED Requirements

### Requirement: Editor footer without Undo and Redo buttons
The editor footer SHALL omit Undo and Redo buttons and any spacing or section separator used exclusively by that button group. The remaining controls SHALL retain their existing behavior and alignment.

#### Scenario: Footer omits history buttons in standalone and Office modes
- **WHEN** the editor footer renders in standalone or Office mode under either Light or Dark theme
- **THEN** no Undo or Redo button is displayed
- **AND** output target, Font size, Zoom, and Save controls remain on the footer row without an empty history-button group

### Requirement: Consistent Tabler icons for navigation and secondary views
The desktop application SHALL render Tabler UI icons across primary navigation, batch document conversion controls, and About metadata using theme-aware tinting while preserving existing button height tiers (`30px`, `24px`) and full-width secondary card layouts.

#### Scenario: Status bar navigation, Back buttons, Batch DOCX actions, and About metadata show assigned icons
- **WHEN** the user navigates between the editor, **Batch DOCX**, **Settings**, and **About** views
- **THEN** the status bar navigation buttons display `file-type-docx`, `settings`, and `info-circle`, and the **Back** buttons display `chevron-left` in both themes
- **AND** the **Batch DOCX** actions display `file` for **Add DOCX files…**, `folder` for **Add folder…**, `arrows-left-right` for **Convert**, `folder-open` for **Open output folder**
- **AND** the **About** metadata rows display `user` for **Author**, `license` for **License**, and `brand-github` for **GitHub**

#### Scenario: Batch DOCX empty queue shows controls without a drop zone
- **WHEN** the user opens **Batch DOCX** with no files queued
- **THEN** the view displays its Input and Options & Actions controls without an empty drop-zone frame or a `file-upload` icon
- **AND** dropping supported files continues to queue them for conversion

## MODIFIED Requirements

### Requirement: Uniform button typography and height tiers
The desktop application SHALL use a consistent `30px` standard height for footer controls and Settings opacity controls and a `24px` compact height with non-zero vertical padding for inline actions. Labeled controls SHALL use consistent UI typography.

#### Scenario: Footer controls and Save button align at standard button height
- **WHEN** the editor footer is rendered in either standalone or Office mode
- **THEN** the **MathType**, **OMML**, **Save**, **Font size**, and **Zoom** controls share the `30px` standard control height, and text controls use consistent button font sizing

#### Scenario: Compact inline controls avoid collapsed zero-padding text buttons
- **WHEN** contextual matrix controls (`+ row`, `− row`, `+ col`, `− col`) or status bar action buttons (`Retry`, `Next session`) are displayed
- **THEN** they render at the `24px` compact button height with balanced vertical padding and the same UI text family scale

### Requirement: Footer Font size and Zoom level-fill controls with wheel adjustment
The editor footer SHALL place labeled **Zoom** and **Font size** level-fill boxes side by side, support drag, numeric entry, and hover-wheel adjustment, and disable them during modal or busy states while keeping them enabled during dirty LaTeX typing.

#### Scenario: Footer numeric controls preserve sizing, ranges, steps, and disabled gating
- **WHEN** the editor footer renders or handles input while idle, busy, displaying a modal, or accepting dirty LaTeX input
- **THEN** the editor footer renders **Zoom** (`150%..=400%` in `10%` steps, without a Reset button) beside **Font size** (`6.0..=72.0 pt` in `1 pt` steps) with external labels, `30px` height, and `6px` corner radius
- **AND** both controls are disabled during modal or busy states and remain enabled during dirty LaTeX typing, while **Save** is disabled during dirty LaTeX typing
- **AND** both boxes omit right-side spinner arrows, paint a proportional soft-accent left fill behind centered text, and support horizontal drag, direct numeric entry, and hover mouse-wheel stepping

#### Scenario: Footer renders Zoom beside Font size without Reset or Settings Canvas zoom card
- **WHEN** the desktop application renders in Light or Dark mode at the supported minimum window size or larger
- **THEN** **Zoom** (`200%` by default) sits beside **Font size** on the single footer row with external `Font size` and `Zoom` labels, no Reset button, and no `Canvas zoom` card in **Settings**

#### Scenario: Font size and Zoom boxes paint a proportional soft-accent left fill without spinner arrows
- **WHEN** **Font size** (`6.0..=72.0 pt`) and **Zoom** (`150%..=400%`) render in idle, hovered, or disabled states
- **THEN** each `30px`-tall `6px`-rounded box paints its neutral track fill (`control_bg`, `control_hover_bg` on hover, or `control_disabled_bg` when disabled), fills the left `(value - min) / (max - min)` fraction with a soft blended accent tint (muted when disabled) behind centered `text_primary` / `text_disabled` text, omits right-side up/down spinner arrows, and keeps a `1px` accent border when focused for text entry

#### Scenario: Dragging, typing, and hovering with mouse wheel adjust Font size and Zoom consistently
- **WHEN** the user drags horizontally, clicks to type a value, or scrolls the mouse wheel while hovering over an enabled **Font size** or **Zoom** box (outside active text-edit mode, including during dirty LaTeX typing)
- **THEN** horizontal dragging adjusts **Font size** in `1 pt` steps (`4.0 / width` speed) and **Zoom** in `10%` (`0.1`) steps (`1.0 / width` speed), and mouse wheel scrolling steps **Font size** by `±1 pt` and **Zoom** by `±10%` clamped to valid bounds
- **AND** **Save** stays disabled during dirty LaTeX typing, and opening a modal disables the entire footer

### Requirement: Consistent selectable target option buttons in editor footer
The editor footer SHALL render the **MathType** and **OMML** output target selector as a borderless `30px`-tall, `6px`-rounded selectable option button group styled identically to the option selectors in **Settings**, spaced `8px` apart horizontally and vertically centered on the footer row alongside **Font size**, **Zoom**, **Save**, and section separators, and SHALL keep **MathType** / **OMML** enabled during `draft_dirty` edits unless disabled by a modal or `busy` state.

#### Scenario: Footer MathType and OMML buttons match Settings selectable button styling and footer alignment
- **WHEN** the editor footer renders in Light mode or Dark mode (enabled, during `draft_dirty`, or disabled by modals)
- **THEN** **MathType** and **OMML** render without circular radio indicators as `30px`-tall, `6px`-rounded borderless buttons (`selected_bg`/`selected_fg` for the active target and `control_bg`/`text_primary` for the inactive target), separated by `8px` horizontal spacing and sharing the vertical centerline of **Font size**, **Zoom**, and **Save**

#### Scenario: Clicking MathType or OMML in the footer switches the active target
- **WHEN** the user clicks the unselected **MathType** or **OMML** button in the footer (including while `draft_dirty` is true without an active modal)
- **THEN** the clicked button adopts the active selected styling, the other target reverts to neutral control styling, the output target updates and persists immediately, and keyboard focus restores to the active editor surface

### Requirement: Minimum window and Equation Canvas layout
The desktop application SHALL launch at its supported minimum inner size. That size SHALL fit the full sidebar, padded three-row palette, fixed-height LaTeX source, and complete single-row editor footer in standalone and Office mode. The Equation Canvas SHALL use the remaining space with uniform `8px` vertical gaps to the palette and LaTeX source, and the LaTeX source SHALL have a matching gap to the footer.

#### Scenario: Default launch opens with balanced canvas height
- **WHEN** the desktop application opens with its default viewport configuration
- **THEN** its inner size matches the supported minimum of `1058 x 570` logical pixels, the top palette panel reserves `8px` top and bottom padding around its three-row tile grid, and the LaTeX source panel reserves its fixed `88px` height (`80px` input below an `8px` top gap)
- **AND** the Equation Canvas fills the remaining central area with uniform `8px` vertical spacing below the palette divider, above the LaTeX source box, and below the LaTeX source box to the footer divider

#### Scenario: The complete editor footer fits at the minimum size
- **WHEN** the editor is displayed at the supported minimum window size in a standalone or Office session
- **THEN** the target options, numeric controls, and right-aligned **Save MathML** or **Save & Return to Document** button fit on one row without clipping or overlapping

## REMOVED Requirements

### Requirement: Consistent Tabler icon assignments across desktop views
**Reason**: Its footer Undo/Redo icon scenario is obsolete after removing the history buttons. The remaining icon behavior is preserved by the replacement requirement.
**Migration**: Use "Consistent Tabler icons for navigation and secondary views" for navigation, Batch DOCX, and About icons; use keyboard shortcuts on the focused editing surface for Undo/Redo.
