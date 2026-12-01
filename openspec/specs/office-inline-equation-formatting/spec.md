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
