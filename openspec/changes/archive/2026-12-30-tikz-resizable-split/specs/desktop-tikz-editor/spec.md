# Spec Delta

## MODIFIED Requirements

### Requirement: Footer controls and tikz.tex template modal
The pane headers SHALL use 13.5 px Nunito Medium titles (**Preview** stays constant), right-aligning **Add CWL** / **Template** on the left and zoom plus **Preview** or **Stop** on the right; inline **Template** swaps to **Reset**, **Cancel**, and **Save**. The footer SHALL place engine, DPI, a vertical separator, and **Column scale** (left of **Image width** in Office) on the left and Save on the right. **Template** SHALL save on **Save**/`Ctrl+S` and warn if `{{TIKZ_CODE}}` is absent.

#### Scenario: Save in the current mode
- **WHEN** the TikZ workspace opens
- **THEN** Office sessions offer Save & Return to Document and standalone sessions offer a split Save button for PNG, SVG and .tex

#### Scenario: Adjust and reset preview zoom
- **WHEN** the user drags or scrolls over the single percentage control or uses Ctrl+wheel on the preview
- **THEN** preview zoom uses the main editor’s 10 percentage point steps within 20% to 400% and persists using the existing background writer
- **AND** clicking the percentage restores 100% and recenters the image without changing document width
- **AND** a previously saved minimum of 25% opens at 20%

#### Scenario: Windows actions keep consoles hidden
- **WHEN** a user opens, previews, saves or toggles a TikZ diagram on Windows
- **THEN** background tools run without displaying PowerShell or Command Prompt windows and errors remain available in the normal application UI

#### Scenario: Compact layout at minimum size
- **WHEN** the user opens TikZ at the minimum supported window size
- **THEN** both pane headers align without separate minus or plus buttons and all controls fit without clipping or overlap in each supported language
- **AND** starting compilation replaces Preview with Stop right of the zoom control in the Preview header while Save remains at the right edge of the footer
- **AND** the footer displays Engine, DPI, a vertical separator, Column scale (and Image width to its right in Office sessions), and Save without clipping or overlap in each supported language

#### Scenario: Editing and saving default tikz.tex template
- **WHEN** a user clicks **Template** (or presses `Alt+T`), edits the preamble inline with full syntax highlighting, line numbers, comments, and indentation, and clicks **Save** or presses `Ctrl+S` while focused in the template editor
- **THEN** the code header hides **TikZ code**, **Add CWL**, and **Template**, showing left-aligned **Reset** and right-aligned **Cancel** and **Save**, and saving persists `tikz_template.tex` atomically, applies it to the figure, refreshes dynamic completion vocabulary, and switches back to **TikZ code** with focus in the code editor without exporting an image
- **AND** **Save** is disabled when the draft matches the current template, **Reset** is disabled when both the draft and active template match the built-in default, **Reset** restores the built-in default while staying in template mode, and **Cancel** discards unsaved edits and returns to **TikZ code**

#### Scenario: Warn when {{TIKZ_CODE}} placeholder is missing or commented
- **WHEN** a user removes `{{TIKZ_CODE}}` or comments it out with `% {{TIKZ_CODE}}` in inline **Template** mode and clicks **Save**, presses `Ctrl+S` while focused in the template editor, or triggers **Preview**
- **THEN** EqnTide blocks saving or compiling, keeps the edited template draft open, and shows a warning dialog
- **AND** dismissing the warning dialog via **Close**, `Esc`, or clicking the backdrop closes only the warning dialog and returns focus to the inline template editor so the user can restore `{{TIKZ_CODE}}` and save

#### Scenario: Standalone export formats
- **WHEN** a user is in standalone mode on the TikZ tab and triggers Save
- **THEN** EqnTide writes the selected format (`PNG` with embedded `EqnTideTikZ` metadata, `SVG`, or `.tex`) atomically to the chosen file path

### Requirement: Office TikZ image width control
The desktop TikZ footer SHALL show a localized, editable Image Width control immediately after **Column scale** only in an Office TikZ session. Width SHALL be independent of preview zoom, column split ratio, and DPI, scoped to the session and included in unsaved changes.

#### Scenario: Edit width
- **WHEN** the user adjusts the width in centimeters and changes preview zoom or column split ratio
- **THEN** the chosen document width stays unchanged and saving uses the rendered aspect ratio without recompiling solely for width

#### Scenario: Standalone
- **WHEN** the user opens the standalone TikZ workspace
- **THEN** the footer has no image width control and exports retain their native dimensions

## ADDED Requirements

### Requirement: Adjustable TikZ column split with lightweight drag preview
The TikZ workspace SHALL split its two cards by a persisted ratio (`0.2..=0.8`, default `0.5`) across the `SPACE_MD` gap with no inter-column handle. The footer SHALL place a vertical separator before a keyboard-accessible **Column scale** control (`<left>/<right>`) with `5%` drag/wheel/arrow steps and click-to-edit entry. During primary-button drags, the workspace SHALL show two lightweight Batch-drop-styled frames with zero text reflow or disk writes until release.

#### Scenario: Default 50/50 split and clean card gap
- **WHEN** a user opens the TikZ workspace with default preferences
- **THEN** the left and right cards each occupy 50% of the available workspace width separated by the standard `SPACE_MD` gap with no interactive divider icon between them
- **AND** the footer displays a vertical separator after DPI followed by **Column scale** showing `50/50`

#### Scenario: Drag Column scale with lightweight two-frame preview
- **WHEN** a user drags the footer **Column scale** control with the primary mouse button across the `20/80` to `80/20` range
- **THEN** the workspace immediately replaces both panes with two lightweight accent-tinted dashed rounded frames displaying the live percentages in `5%` increments while performing zero TikZ source layout passes and zero preference disk writes during the drag
- **AND** releasing the pointer commits the chosen ratio, restores the real code and preview panes (plus prior keyboard focus), invalidates stale `Ctrl+Wheel` preview geometry, and persists the updated ratio once

#### Scenario: Cancel an active Column scale drag safely
- **WHEN** the user presses `Esc`, the window loses focus, a blocking modal opens, or the primary pointer button is no longer held during a **Column scale** drag
- **THEN** the workspace exits the two-frame drag preview immediately without getting stuck, restores the real panes and prior focus, and writes no disk update if the ratio was cancelled or unchanged

#### Scenario: Adjust Column scale via keyboard, wheel, or direct entry
- **WHEN** the user focuses **Column scale** in the Footer zone and presses `Left`/`Right`/`Up`/`Down`, scrolls the mouse wheel over it, or clicks/`Enter`s to type `30`, `30%`, or `30/70`
- **THEN** arrow keys and mouse wheel step the split ratio in `5%` increments within `20/80`..`80/20`, direct text entry parses and clamps the ratio within `20/80`..`80/20`, the panes update immediately, and the preference persists using the non-blocking settings path
- **AND** an open TikZ completion popup is dismissed before resizing

### Requirement: Two-tier responsive TikZ pane headers and stale preview badge
The TikZ pane headers SHALL compact in two tiers: Tier 1 hides the pane title (**TikZ code** or **Preview**) when tight; Tier 2 renders icon buttons (**Add CWL**, **Template**, **Preview**) as icon-only with tooltips while keeping the zoom control full-width. When a preview is outdated, the right header title SHALL stay **Preview**, the **Preview** button SHALL show a top-right circular accent dot with a cutout ring in both full and icon-only states, and its tooltip SHALL show the stale notice.

#### Scenario: Narrow code pane hides title first, then collapses buttons to icons
- **WHEN** the user narrows the TikZ code pane so `TikZ code` plus `Add CWL` and `Template` no longer fit, and then narrows it further to `20%` at the minimum window size across every registered locale
- **THEN** Tier 1 hides the `TikZ code` heading while keeping full `Add CWL` and `Template` buttons
- **AND** Tier 2 switches `Add CWL` and `Template` to icon-only buttons (`file-upload` and `template`) with their localized hover tooltips intact so no button clips or overflows

#### Scenario: Narrow preview pane keeps zoom full and preserves stale dot on icon-only Preview
- **WHEN** a successful TikZ preview becomes outdated after editing code and the user narrows the preview pane toward `20%` at the minimum window size across every registered locale
- **THEN** the header title remains `Preview` (never the long stale string) when visible, Tier 1 hides `Preview` when space tightens, and Tier 2 collapses the `Preview` button to its `eye` icon while keeping the `76px` zoom control at full width
- **AND** the top-right circular accent dot remains clearly visible on the `Preview` button in both full-button and icon-only states, and hovering the button shows the localized stale notice with `Ctrl+Enter`

#### Scenario: Narrow Template header and empty preview remain readable at 20% width
- **WHEN** a user views inline **Template** mode in a `20%` left pane or an empty preview placeholder in a `20%` right pane at the minimum window size across all registered locales
- **THEN** the inline **Template** header controls (`Reset`, `Cancel`, `Save`) compact horizontal spacing cleanly without clipping, and the empty preview placeholder wraps centered inside the pane bounds without horizontal clipping
