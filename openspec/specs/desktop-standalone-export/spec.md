# desktop-standalone-export Specification

## Purpose

Allows standalone desktop users to choose between PNG image, vector EMF, and MathML export from a unified footer split button and write rendered or serialized equations safely to disk.

## Requirements

### Requirement: Standalone split Save button with format menu
In standalone mode, the desktop editor footer SHALL display a right-aligned primary split button showing the active format (`Save PNG`, `Save EMF`, or `Save MathML`) and a trailing chevron that toggles an upward, right-aligned format popup; Office sessions SHALL keep a single **Save & Return to Document** button.

#### Scenario: Fresh standalone launch defaults to Save PNG split button
- **WHEN** the desktop application launches standalone with default settings
- **THEN** the right-aligned footer primary control is a split button whose primary label reads `"Save PNG"` with a trailing chevron toggle on its right

#### Scenario: Office session keeps a single Save & Return to Document button
- **WHEN** the desktop application is editing an active Office add-in session
- **THEN** the footer renders a single `"Save & Return to Document"` button with no format chevron toggle or standalone format popup

#### Scenario: Clicking the chevron opens an upward right-aligned format menu
- **WHEN** the user clicks the chevron segment of the standalone split Save button while saving is enabled
- **THEN** a foreground format popup opens above the split button with its right edge aligned to the split button's right edge, listing `PNG`, `EMF`, and `MathML` with the active format highlighted

#### Scenario: Selecting a format updates the button without immediately saving
- **WHEN** the format popup is open and the user selects `EMF` (or `MathML` or `PNG`)
- **THEN** the popup closes, the split button's primary label updates immediately to `"Save EMF"` (or `"Save MathML"` / `"Save PNG"`), and no OS file-save dialog opens until the user triggers Save

#### Scenario: Format popup dismisses on outside click, Escape, or disabled state
- **WHEN** the format popup is open and the user clicks outside the popup and chevron, presses `Esc`, opens a modal dialog, or enters a state where saving is disabled (such as invalid/unparsed LaTeX source, active command input, or busy export)
- **THEN** the format popup closes cleanly without altering the selected format or closing the window

### Requirement: Standalone PNG, EMF, and MathML file export
Triggering Save in standalone mode (by clicking the split button's primary segment, pressing `Ctrl+S`, or clicking **Save** in the unsaved-changes confirmation modal) SHALL open a native save dialog configured for the active standalone save format and write the corresponding equation output atomically to the selected path using the active font size and symbol notation preference.

#### Scenario: Exporting PNG produces a high-DPI transparent equation image
- **WHEN** the active standalone save format is `PNG` and the user confirms a destination path in the save dialog
- **THEN** the dialog defaults to `equation.png` with a `*.png` filter, the desktop application applies the active symbol notation and footer font size, renders black equation glyphs on a transparent background as a valid PNG image, and writes the file atomically to disk

#### Scenario: Exporting EMF produces a vector metafile with embedded MTEF
- **WHEN** the active standalone save format is `EMF` and the user confirms a destination path in the save dialog
- **THEN** the dialog defaults to `equation.emf` with a `*.emf` filter, the desktop application applies the active symbol notation and footer font size, renders a font-independent vector EMF picture (embedding MTEF when supported by the equation), and writes the file atomically to disk

#### Scenario: Exporting MathML produces serialized MathML XML
- **WHEN** the active standalone save format is `MathML` and the user confirms a destination path in the save dialog
- **THEN** the dialog defaults to `equation.mathml` with a `*.mathml` filter and writes the current equation's serialized MathML XML atomically to disk

#### Scenario: Missing file extension is completed for the active format
- **WHEN** the user confirms a destination filename without an extension in the save dialog (for example `formula`)
- **THEN** the desktop application appends `.png`, `.emf`, or `.mathml` matching the active standalone save format before writing the file

#### Scenario: Export errors report cleanly without leaving partial files
- **WHEN** rendering or writing the standalone export fails (for example due to an unwritable destination directory)
- **THEN** no truncated destination file is left behind, the error is shown in the status bar, and the editor remains usable without losing the current equation
