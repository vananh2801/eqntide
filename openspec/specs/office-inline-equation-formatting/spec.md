# office-inline-equation-formatting Specification

## Purpose

Preserves normal text continuation formatting across inline equation insertion and editing sessions in Microsoft Word and WPS Writer.

## Requirements

### Requirement: Inline insertion preserves text continuation formatting
Word and WPS Writer SHALL preserve supported, unambiguous font family, size, bold, and italic from the insertion caret for text typed after a successful desktop equation insertion. The continuation caret SHALL use normal baseline position with subscript and superscript disabled.

#### Scenario: Continue a 72pt sentence after inserting a fraction
- **WHEN** the user types `Tìm ` at 72pt, opens Insert Equation, enters `\dfrac{1}{2}`, saves with Ctrl+S, and types more text
- **THEN** the added text remains 72pt with the captured font family, bold, and italic
- **AND** the caret is after the equation and new text uses the normal baseline

#### Scenario: Insert between existing text
- **WHEN** the user inserts an inline equation between existing text runs with different formatting
- **THEN** text typed immediately after insertion uses the formatting captured at the original caret
- **AND** pre-existing text and paragraph formatting outside the insertion remain unchanged

### Requirement: Equation size is independent of continuation size
Word and WPS Writer SHALL restore the captured continuation size regardless of the equation size selected in the desktop editor.

#### Scenario: Change equation size before saving
- **WHEN** the original insertion caret is 72pt and the user changes equation size to 24pt in the editor before saving
- **THEN** the inserted equation uses the requested equation size and subsequently typed prose remains 72pt

### Requirement: Editing restores surrounding prose formatting
After replacing an existing inline equation, Word and WPS Writer SHALL restore continuation formatting from adjacent plain text in the same paragraph, preferring preceding text and then following text. If neither exists, they SHALL use valid paragraph text defaults. Equation baseline and font properties SHALL NOT determine prose continuation formatting.

#### Scenario: Edit an equation after large prose
- **WHEN** the user edits an existing inline equation preceded by 72pt prose and saves
- **THEN** continued typing after the replacement remains 72pt with that prose's supported font properties

#### Scenario: Equation starts a paragraph
- **WHEN** an edited equation has no preceding plain text but is followed by 24pt prose in the same paragraph
- **THEN** continuation uses the following prose's supported font properties

#### Scenario: Equation occupies its own paragraph
- **WHEN** an edited equation has no adjacent plain text in its paragraph
- **THEN** continuation uses valid paragraph text defaults with normal baseline

### Requirement: Continuation formatting belongs to one session
Captured continuation formatting SHALL apply only to its originating document and equation session. Unsupported or ambiguous properties SHALL be omitted without blocking successful insertion. Cancellation, failure, and supersession SHALL discard the captured formatting.

#### Scenario: Cancel and insert in a different context
- **WHEN** the user cancels a session opened at 72pt and opens a new one at 24pt
- **THEN** saving the new session restores 24pt and does not reuse the cancelled session's formatting

#### Scenario: A font property is unavailable
- **WHEN** the host cannot supply a valid font property for the captured context
- **THEN** insertion still completes and no invalid property value is applied to the caret

### Requirement: Toggle TeX preserves continuation formatting
Word and WPS Writer SHALL preserve the original prose continuation size and supported font properties after successful single or batch Toggle TeX conversion. Restoring caret formatting SHALL NOT change existing surrounding text or a highlighted selection.

#### Scenario: Toggle LaTeX at 72pt into a formula
- **WHEN** a user toggles a 72pt LaTeX expression into a formula and continues typing after the formula
- **THEN** the newly typed prose remains 72pt instead of inheriting 13pt from the imported package

#### Scenario: Toggle a selected formula into LaTeX
- **WHEN** a user toggles an equation surrounded by 72pt prose into LaTeX and continues typing at a collapsed caret
- **THEN** continuation retains the surrounding prose formatting

#### Scenario: Complete a batch toggle
- **WHEN** a batch toggle leaves the caret collapsed after a converted item
- **THEN** continuation uses that item's captured text context
- **AND** surrounding text keeps its existing formatting

### Requirement: Insert Equation tolerates host document wrappers
WPS Writer SHALL open the desktop editor for Insert Equation when the host returns different JavaScript wrappers referring to the same active document.

#### Scenario: ActiveDocument returns fresh wrappers
- **WHEN** the user clicks Insert Equation and successive host document wrappers identify the same document
- **THEN** the add-in opens the equation session and launches the desktop editor

### Requirement: Continuation formatting survives caret re-entry
Inline MathType insertion SHALL persist the source prose font properties on the document's equation carrier run, independently of its image dimensions and baseline. Returning to the equation boundary after navigation or reopening SHALL inherit the persisted prose properties.

#### Scenario: Navigate left and right after inserting without typing
- **WHEN** a user inserts an inline equation after 72pt prose, types nothing, moves left of the equation, and moves right again
- **THEN** text typed after the equation retains 72pt and the source bold and italic values

#### Scenario: Return from a 13pt paragraph below
- **WHEN** a user moves from a following 13pt paragraph back to the end of the 72pt equation paragraph
- **THEN** subsequent text uses the persisted 72pt context
- **AND** the following paragraph remains 13pt

#### Scenario: Save and reopen before continuing
- **WHEN** a user saves and reopens a document after inserting a 72pt inline equation
- **THEN** the document retains explicit 72pt prose properties on the equation carrier run without changing its image size or baseline

#### Scenario: Type the first letter after crossing an inserted equation in WPS Writer
- **WHEN** a WPS Writer user inserts an inline MathType equation with nonzero depth in normal prose, presses Left then Right across it, and types a letter
- **THEN** the first letter SHALL have a font position of zero points and retain the source prose font family, size, bold and italic
- **AND** the equation keeps its alignment and adjacent text and paragraph marks retain their formatting

On WPS Writer 12.1.2.29182, immediate typing passed even on the affected release. The regression check must inspect the first typed character after keyboard navigation. In the native fraction fixture, the picture retained −14pt while the first letter had 0pt. WPS can reconstruct the hidden field terminator when opening a document saved before any letter was typed. Record that bare-equation reopen case separately from a save after typing (see `docs/OFFICE_ADDIN_NATIVE_TESTS.md`).

#### Scenario: WPS exposes an EMBED field before it exposes the inline shape
- **WHEN** WPS imports the inline MathType equation as a verifiable EMBED field but its shape collection is still empty
- **THEN** typing immediately or after one Left and one Right produces ordinary prose at 0pt
- **AND** the equation retains its own vertical position and arrow traversal needs no extra keystroke

#### Scenario: WPS inserts immediately before intentionally shifted prose
- **WHEN** the user inserts in normal prose immediately before a raised or lowered suffix, crosses the new equation with Left then Right, and types a letter
- **THEN** only the newly typed letter takes the normal prose baseline
- **AND** the suffix and paragraph mark retain their original formatting after typing and after saving and reopening

#### Scenario: WPS exposes an ambiguous or adjacent field
- **WHEN** the import cannot identify exactly one complete MathType field inside its own inserted range
- **THEN** the add-in uses the verified insertion endpoint for caret placement and preserves the formatting of adjacent fields, objects and prose

### Requirement: Equation rendering size follows the source context
Word SHALL send an explicit source font size when converting LaTeX to an equation. Each formula in a batch SHALL use its own source range size. New inline insertion at a text size boundary SHALL prefer preceding text in the same paragraph, matching WPS, while preserving the separately captured continuation format.

#### Scenario: Toggle 72pt LaTeX
- **WHEN** the user toggles a 72pt LaTeX expression into an equation in Word
- **THEN** the conversion request specifies 72pt and the resulting equation is rendered at that size

#### Scenario: Insert between large left text and small right text
- **WHEN** the caret is between 72pt text on the left and 13pt text on the right in the same paragraph and the user inserts an equation
- **THEN** the equation editor opens with 72pt rendering size
- **AND** existing right-side text remains 13pt

#### Scenario: Toggle several source sizes
- **WHEN** a Word selection contains separate LaTeX formulas at 24pt and 72pt
- **THEN** each formula is converted using its own source size

### Requirement: Baseline correction is limited to owned equation operations
Word and WPS Writer SHALL limit baseline correction to the verified equation carrier and continuation caret of a successful EqnTide operation. Navigation and document events SHALL preserve intentional raised or lowered text, subscript, superscript and pre-existing paragraph formatting outside that operation. Nonzero position alone SHALL NOT authorize correction.

#### Scenario: Navigate past intentionally raised or lowered prose
- **WHEN** the user clicks or moves the caret after ordinary text with an intentional positive or negative font position
- **THEN** the text and its paragraph retain their original position and supported font properties
- **AND** the add-in does not change content solely because a selection or document event occurred

#### Scenario: Type or navigate in ordinary superscript and subscript
- **WHEN** the user works in ordinary superscript or subscript text without a pending EqnTide operation
- **THEN** the existing characters and typing format remain unchanged by the add-in

#### Scenario: Insert next to existing raised text
- **WHEN** a successful equation insertion is followed by pre-existing raised or lowered text in the same paragraph
- **THEN** the continuation caret uses the captured prose family, size, bold and italic with a normal baseline
- **AND** the pre-existing following text and paragraph mark retain their original formatting

#### Scenario: Finish a failed or cancelled operation
- **WHEN** an EqnTide operation fails, is cancelled or is superseded
- **THEN** its baseline-correction authority ends and cannot affect later typing or another document

#### Scenario: Host does not expose imported equation handles
- **WHEN** the equation package is successfully inserted but the host has not exposed its shape or native equation handle
- **THEN** the available package baseline and persisted continuation properties are retained
- **AND** the add-in does not scan or normalize unrelated text to compensate for the missing handle
