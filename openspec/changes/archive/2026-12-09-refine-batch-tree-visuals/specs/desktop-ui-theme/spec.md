# Spec Delta

## MODIFIED Requirements

### Requirement: Ayu Light and Dark theme palette
The desktop application SHALL use layered Zed Editor–inspired Ayu neutral surfaces with readable contrast in Light and Dark modes, a default amber/orange accent on the specified interactive elements, and neutral Batch tree guides and checkbox captions.

#### Scenario: Ayu surfaces and accent assignments remain consistent across controls
- **WHEN** the desktop application styles surfaces, controls, selections, or progress indicators in Light or Dark mode
- **THEN** The desktop application SHALL style both Light and Dark modes using Zed Editor–inspired Ayu neutral surfaces—bright off-white surfaces in Light mode stepping progressively deeper across window backdrop (`app_bg`), panels (`panel_bg`), cards (`card_bg`), and interactive controls (`control_bg`, `control_hover_bg`, `control_active_bg`, as well as tinted `selected_bg` / `selected_hover_bg`) so cards are darker than `app_bg` and both unselected and selected controls sit darker than surrounding surfaces while deepening across idle, hover, and active states, and deep warm charcoal/obsidian surfaces in Dark mode where interactive controls render brighter than surrounding surfaces (`app_bg`, `panel_bg`, `card_bg`) so `app_bg`, `panel_bg`, `card_bg`, and `control_bg` remain visually distinct without surface/control borders—paired with readable foreground contrast and an Ayu signature amber/orange default accent color across selections (including inline `\command` popup suggestions, `ComboBox` selected rows, and footer target option buttons), keyboard focus rings on modal action buttons and text-editing cursors, level-fill opacity controls, checkboxes, hyperlinks, primary actions, and the Batch DOCX progress bar, while keeping Batch folder tree guides derived from `border_hover` and checkbox captions neutral, with Batch row dividers absent.

#### Scenario: Light and Dark modes apply layered neutral surfaces and legible contrast
- **WHEN** the desktop application renders in either Light mode or Dark mode with the default solid theme
- **THEN** window backgrounds (`app_bg`), panels (`panel_bg`), cards (`card_bg`), Equation Canvas / LaTeX surfaces (`pal.bg`), and interactive controls (`control_bg`, `selected_bg`) use distinct layered Ayu neutral tones with high-contrast text and icons and the Ayu amber/orange accent without requiring 1px surface or control borders, with Light-mode surfaces stepping darker from `app_bg` -> `panel_bg` -> `card_bg` -> `control_bg` / `selected_bg` (deepening on hover/active) and Dark-mode controls brighter than surrounding dark surfaces (brightening on hover/active)

#### Scenario: Inline canvas command popup aligns leading backslash and highlights selected suggestions with active accent
- **WHEN** the user types `\` on the Equation Canvas to open the inline command entry popup and navigates candidate suggestions
- **THEN** the leading `\` prefix is vertically centered with the adjacent command text input, the input box uses a distinct borderless surface fill (`control_bg` or `extreme_bg`), the `\` prefix uses the active theme accent color, and the active suggestion row renders with `selected_bg` and `selected_fg` without an outer popup or selection border

#### Scenario: Batch progress bar and dropdown selections use active accent with crisp contrast
- **WHEN** the Batch DOCX view displays a conversion progress bar (at `0%` or partial progress) or the user opens a `ComboBox` dropdown (`batch-target`, `matrix-fence`)
- **THEN** the progress bar renders borderless with no partial fill stub at `0%` and fills progress with `primary_bg` using split-contrast `primary_fg` text over the filled region and `text_primary` text over the unfilled track, while selected `ComboBox` rows use `selected_bg` and `selected_fg` without a border stroke

#### Scenario: Checkboxes, footer radios, hover borders, and DragValue focus reflect active accent without tinting excluded frames
- **WHEN** interactive controls render across **Editor**, **Batch DOCX**, and **Settings** in enabled, disabled, hovered, or focused states
- **THEN** checked/indeterminate checkboxes outside the Batch tree tint their box indicators with the active accent when enabled and opaque `control_disabled_bg` + `disabled_accent()` when disabled while keeping labels neutral; Batch tree selection SVGs use the active accent when marked and enabled, `disabled_accent()` when marked and disabled, and muted neutral tint when unmarked, preserving transparent SVG backgrounds; selected footer target buttons (`MathType` / `OMML`) use `selected_bg` and `selected_fg`; hovered buttons transition to `control_hover_bg` without a border stroke; focused `DragValue` edits indicate active focus without adding idle borders; and Batch folder tree guides use neutral `border_hover` at reduced intensity

## ADDED Requirements

### Requirement: Subtle Batch tree connectors without row dividers
The populated Batch DOCX queue SHALL omit horizontal row dividers and retain continuous, neutral tree connectors approximately 1 logical pixel thick. Connectors SHALL be visually quieter than row icons and labels and remain visible without hover in Light and Dark modes.

#### Scenario: Deep hierarchy retains readable branches
- **WHEN** the queue displays several expanded folder levels and sibling files
- **THEN** faint vertical guides and short horizontal branches show parent/child relationships without crossing row controls
- **AND** the final sibling branch terminates at its row center and no row-wide divider is drawn

#### Scenario: Scrolled tree preserves connector continuity
- **WHEN** part of an expanded tree scrolls outside the queue viewport
- **THEN** visible ancestor guides remain continuous across rows and stop at the correct final descendant

### Requirement: Borderless Batch tree disclosure chevrons
Batch folder rows SHALL use a right-pointing chevron when collapsed and a down-pointing chevron when expanded, replacing plus/minus controls. Each disclosure control SHALL have a 24px square interaction area, transparent idle fill, neutral hover fill, visible keyboard focus, and an accessible expand/collapse name.

#### Scenario: Pointer and keyboard expand folders independently of selection
- **WHEN** a user activates a folder chevron by pointer or keyboard
- **THEN** its expansion state and chevron direction change without altering descendant selections or retained results
- **AND** expansion remains available during conversion while checkbox editing remains disabled

#### Scenario: Pointer activation does not leave a persistent focus highlight
- **WHEN** a user clicks a disclosure chevron and then moves the pointer outside its interaction area
- **THEN** its control background and focus outline disappear without requiring list scrolling
- **AND** keyboard navigation can still focus and activate the chevron with visible focus feedback

### Requirement: Simple stateful icons and aligned Batch tree columns
Batch queue rows SHALL use neutral 16px Tabler outline icons: `folder` for collapsed groups, `folder-open` for expanded groups, and `file` for documents. At equal depth, folder and file rows SHALL align checkbox, icon, and name columns, reserving an empty disclosure slot for files and using a consistent 24px depth increment.

#### Scenario: Mixed siblings share columns
- **WHEN** a folder contains both documents and subfolders
- **THEN** their checkboxes, icons, and names align at the same depth
- **AND** document icons contain no DOCX lettering and checked indicators retain the active accent color

#### Scenario: Standalone inputs follow the same visual structure
- **WHEN** standalone documents appear under Individual files
- **THEN** they use the same file icon and column alignment as folder-derived documents

### Requirement: Neutral Batch row hover feedback
Batch queue rows SHALL show a subtle neutral background while hovered, without changing row dimensions, text positions, selection state, or expansion state. Row hover SHALL remain distinct from checkbox selection and individual control hover or focus feedback.

#### Scenario: Hover feedback across themes and backgrounds
- **WHEN** the pointer moves between queue rows in Light or Dark mode with Solid or Image backgrounds and default or adaptive accent
- **THEN** the hovered row receives a bounded neutral background while connectors, icons, names, and statuses remain legible
- **AND** hovering or clicking otherwise noninteractive row space does not toggle selection or expansion

### Requirement: Uniform Batch icon grid
Batch queue rows SHALL center 16px chevron, checkbox, and folder/file artwork in consecutive 24px square slots. The center spacing SHALL equal the 24px tree depth increment so child disclosure icons align with parent checkboxes and child checkboxes align with parent folder icons. Document rows SHALL reserve the same disclosure slot.

#### Scenario: All leading icons follow one grid
- **WHEN** expanded and collapsed folders, selected and unselected documents, and partial-selection groups appear at multiple depths
- **THEN** the three leading icon slots have equal center spacing and shared vertical centers
- **AND** matching columns align across rows in Light and Dark modes at 100% and 125% scale

### Requirement: SVG Batch selection indicators
Batch checkboxes SHALL render the supplied Tabler `square` and `square-check` icons for unselected and selected states, and `square-minus` for partial groups. Selection indicators SHALL retain active-accent tinting, checkbox accessibility, keyboard activation, disabled editing during conversion, and the same 24px target in every state.

#### Scenario: Checkbox artwork changes without shifting columns
- **WHEN** a user changes document or folder selection by pointer or keyboard
- **THEN** the appropriate SVG or partial-selection indicator appears without moving neighboring icons or names
- **AND** group actions include collapsed descendants and preserve recorded outcomes

### Requirement: Inset Batch icons with uniform hover squares
Batch tree rows SHALL reserve an 8px left inset before the icon grid, with tree guides aligned to that grid. Chevron, checkbox, and folder/file icon hover backgrounds SHALL be 24px square with the shared control corner radius. Decorative icons SHALL retain their existing non-clickable behavior.

#### Scenario: Hovering the first icon leaves a visible left inset
- **WHEN** the pointer hovers over a root disclosure icon
- **THEN** its hover square remains 8px inside the row hover background without touching the left edge
- **AND** tree guides and descendant icon columns share the same inset

#### Scenario: All leading icons use equal hover squares
- **WHEN** the pointer moves between a row's chevron, checkbox, and folder/file icon
- **THEN** each uses the same 24px square hover background without shifting artwork or names
- **AND** decorative-icon activation does not change selection or expansion
