# Spec Delta

## MODIFIED Requirements

### Requirement: Ayu Light and Dark theme palette
The desktop application SHALL use layered Zed Editor–inspired Ayu neutral surfaces with readable contrast in Light and Dark modes, a default amber/orange accent on the specified interactive elements, and neutral Batch tree guides and checkbox captions.

#### Scenario: Ayu surfaces and accent assignments remain consistent across controls
- **WHEN** the desktop application styles surfaces, controls, selections, or progress indicators in Light or Dark mode
- **THEN** The desktop application SHALL style both Light and Dark modes using Zed Editor–inspired Ayu neutral surfaces—bright off-white surfaces in Light mode stepping progressively deeper across window backdrop (`app_bg`), panels (`panel_bg`), cards (`card_bg`), and interactive controls (`control_bg`, `control_hover_bg`, `control_active_bg`, as well as tinted `selected_bg` / `selected_hover_bg`) so cards are darker than `app_bg` and both unselected and selected controls sit darker than surrounding surfaces while deepening across idle, hover, and active states, and deep warm charcoal/obsidian surfaces in Dark mode where interactive controls render brighter than surrounding surfaces (`app_bg`, `panel_bg`, `card_bg`) so `app_bg`, `panel_bg`, `card_bg`, and `control_bg` remain visually distinct without surface/control borders—paired with readable foreground contrast and an Ayu signature amber/orange default accent color across selections (including inline `\command` popup suggestions, `ComboBox` selected rows, and footer target option buttons), borderless keyboard-focus highlighting (`selected_bg` / `selected_fg`) on dialog action buttons, text-editing cursors, level-fill opacity controls, checkboxes, hyperlinks, workspace primary actions, and the Batch DOCX progress bar, while keeping Batch folder tree guides derived from `border_hover` and checkbox captions neutral, with Batch row dividers absent.

#### Scenario: Light and Dark modes apply layered neutral surfaces and legible contrast
- **WHEN** the desktop application renders in either Light mode or Dark mode with the default solid theme
- **THEN** window backgrounds (`app_bg`), panels (`panel_bg`), cards (`card_bg`), Equation canvas / LaTeX surfaces (`pal.bg`), and interactive controls (`control_bg`, `selected_bg`) use distinct layered Ayu neutral tones with high-contrast text and icons and the Ayu amber/orange accent without requiring 1px surface or control borders, with Light-mode surfaces stepping darker from `app_bg` -> `panel_bg` -> `card_bg` -> `control_bg` / `selected_bg` (deepening on hover/active) and Dark-mode controls brighter than surrounding dark surfaces (brightening on hover/active)

#### Scenario: Inline canvas command popup aligns leading backslash and highlights selected suggestions with active accent
- **WHEN** the user types `\` on the Equation canvas to open the inline command entry popup and navigates candidate suggestions
- **THEN** the leading `\` prefix is vertically centered with the adjacent command text input, the input box uses a distinct borderless surface fill (`control_bg` or `extreme_bg`), the `\` prefix uses the active theme accent color, and the active suggestion row renders with `selected_bg` and `selected_fg` without an outer popup or selection border

#### Scenario: Batch progress bar and dropdown selections use active accent with crisp contrast
- **WHEN** the Batch DOCX view displays a conversion progress bar (at `0%` or partial progress) or the user opens a `ComboBox` dropdown (`batch-target`, `matrix-fence`)
- **THEN** the progress bar renders borderless with no partial fill stub at `0%` and fills progress with `primary_bg` using split-contrast `primary_fg` text over the filled region and `text_primary` text over the unfilled track, while selected `ComboBox` rows use `selected_bg` and `selected_fg` without a border stroke

#### Scenario: Checkboxes, footer radios, hover borders, and DragValue focus reflect active accent without tinting excluded frames
- **WHEN** interactive controls render across **Editor**, **Batch DOCX**, and **Settings** in enabled, disabled, hovered, or focused states
- **THEN** checked/indeterminate checkboxes outside the Batch tree tint their box indicators with the active accent when enabled and opaque `control_disabled_bg` + `disabled_accent()` when disabled while keeping labels neutral; Batch tree selection SVGs use the active accent when marked and enabled, `disabled_accent()` when marked and disabled, and muted neutral tint when unmarked, preserving transparent SVG backgrounds; selected footer target buttons (`MathType` / `OMML`) use `selected_bg` and `selected_fg`; hovered buttons transition to `control_hover_bg` without a border stroke; focused `DragValue` edits indicate active focus without adding idle borders; and Batch folder tree guides use neutral `border_hover` at reduced intensity

### Requirement: Modal workspace dimming and visible keyboard focus rings
When a desktop modal dialog or blocking operation disables the workspace, the **Equation canvas** SHALL dim uniformly alongside surrounding panels—preserving full `1.0` opacity only during unparsed `draft_dirty` LaTeX typing—while dialog action buttons SHALL highlight keyboard focus with borderless `selected_bg` / `selected_fg` fills and non-dialog workspace buttons SHALL retain their `1.0px` contrast focus borders.

#### Scenario: Equation canvas dims alongside surrounding panels behind modals
- **WHEN** **Finish current equation** or **Custom matrix** is open over the editor view
- **THEN** the **Equation canvas** does not override outer disabled dimming to `1.0` opacity and appears dimmed consistently with the palette, LaTeX source box, sidebar, and footer

#### Scenario: Equation canvas remains full opacity during draft_dirty LaTeX typing
- **WHEN** no modal or `busy` operation is active and the user enters an incomplete LaTeX draft (`draft_dirty == true`)
- **THEN** the **Equation canvas** keeps `1.0` opacity so the last valid equation preview remains crisp and legible

#### Scenario: Keyboard-focused primary and standard buttons show a distinct 1px focus border
- **WHEN** a non-dialog workspace primary button (`Save`, `Convert`) or standard button holds keyboard focus
- **THEN** it renders a clearly visible `1.0px` contrast focus stroke (`tokens.text_primary` in Dark mode / `tokens.primary_fg` in Light mode on primary buttons; `tokens.accent` on standard buttons) distinct from its background fill in both Light and Dark modes without increasing button height or border thickness relative to neighboring buttons

#### Scenario: Keyboard-focused dialog action buttons show borderless accent-tinted highlight without focus borders
- **WHEN** a dialog action button holds keyboard focus in Light mode or Dark mode
- **THEN** it renders borderless (`Stroke::NONE`) with `selected_bg` fill and `selected_fg` text (shifting to `selected_hover_bg` when hovered or pressed), while unfocused dialog action buttons render borderless with `control_bg` (or `control_hover_bg` on hover) and `text_primary`
