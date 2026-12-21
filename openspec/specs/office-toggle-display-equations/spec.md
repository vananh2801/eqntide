# office-toggle-display-equations Specification

## Purpose

Defines bidirectional inline versus centered display ("centerline") equation recognition, paragraph layout, and unified `$$...$$` round-tripping for Toggle LaTeX in Microsoft Word and WPS Writer.

## Requirements

### Requirement: Display LaTeX delimiters toggle to centered standalone MathType equations
When toggling LaTeX expressions delimited by `$$...$$` or `\[...\]` into MathType equations in Microsoft Word or WPS Writer, the add-in SHALL place each converted equation on a centered paragraph with zeroed first-line indentation and trim redundant surrounding horizontal whitespace. Expressions delimited by `$...$`, `\(...\)`, or bare LaTeX selections SHALL remain inline without altering their paragraph alignment.

#### Scenario: Standalone display formula on a left-aligned or indented paragraph
- **WHEN** a paragraph contains only `$$x^2 + 1 = 0$$` or `\[\frac{a}{b}\]` (with optional surrounding spaces or tabs) and has left alignment and a first-line indent, and the user invokes Toggle LaTeX
- **THEN** the formula converts to a MathType equation on that paragraph
- **AND** the paragraph alignment becomes centered with first-line indentation set to zero and redundant surrounding spaces removed

#### Scenario: Inline formula preserves inline placement and paragraph alignment
- **WHEN** a paragraph contains `$x + 1$` or `\(x + 1\)` (alone or with prose) and the user invokes Toggle LaTeX
- **THEN** the formula converts to an inline MathType equation in place
- **AND** the paragraph alignment and indentation remain unchanged

### Requirement: Display LaTeX mixed with prose splits onto its own centered paragraph
When a `$$...$$` or `\[...\]` formula shares a paragraph with preceding text, following text, or both in Microsoft Word or WPS Writer, Toggle LaTeX SHALL split the paragraph so the converted MathType equation occupies its own centered paragraph while the preceding and following prose retain their original paragraph alignment and indentation.

#### Scenario: Display formula surrounded by prose on the same line
- **WHEN** a left-aligned or justified paragraph contains `Ta có $$x^2 + 1 = 0$$ suy ra` and the user invokes Toggle LaTeX
- **THEN** the content splits into three paragraphs: `Ta có` (retaining the original alignment and indentation), the MathType equation centered on its own paragraph with zeroed first-line indent, and `suy ra` (retaining the original alignment and indentation)
- **AND** boundary spaces immediately adjacent to the split points are trimmed

#### Scenario: Display formula at the start or end of a prose paragraph
- **WHEN** a paragraph contains `$$a = b$$ suy ra` or `Ta có \[a = b\]` and the user invokes Toggle LaTeX
- **THEN** the paragraph splits only between the formula and the prose
- **AND** no spurious empty paragraph is created on the side without prose

#### Scenario: Batch selection containing multiple or adjacent display formulas
- **WHEN** a user highlights a range containing mixed inline and display formulas (such as `Cho $x>0$, ta có $$x^2=1$$ và \[y=2\]`) or adjacent display formulas (`$$a=1$$ $$b=2$$`) and invokes Toggle LaTeX
- **THEN** every inline formula converts inline and every display formula converts onto its own centered paragraph
- **AND** earlier formulas in the selection are not shifted or corrupted by later paragraph splits, and adjacent display formulas produce separate centered paragraphs without blank lines between them

### Requirement: Collapsed caret detection spans multi-paragraph display LaTeX blocks
When the user places a collapsed caret inside a multi-paragraph `$$...$$` or `\[...\]` expression separated by single paragraph breaks in Microsoft Word or WPS Writer and invokes Toggle LaTeX, the add-in SHALL detect the full enclosing display formula across contiguous non-empty paragraphs within the same story and table cell (bounded by the scanner span limit) and convert it into a single centered MathType equation.

#### Scenario: Caret placed inside a multi-line display formula
- **WHEN** a document contains `$$`, `\begin{cases} x+y=1 \\ x-y=0 \end{cases}`, and `$$` on consecutive paragraphs and the user places a collapsed caret on the middle paragraph and invokes Toggle LaTeX
- **THEN** the add-in detects the entire `$$...$$` span across those paragraphs
- **AND** replaces it with a single centered MathType equation

#### Scenario: Expansion stops at blank lines and table cell boundaries
- **WHEN** a collapsed caret sits near an unclosed `$$` separated from other paragraphs by a blank paragraph or a table cell boundary
- **THEN** caret expansion stops at the blank paragraph or table cell boundary
- **AND** unrelated paragraphs outside the boundary are neither scanned into the match nor modified

### Requirement: Centered MathType and display OMML equations toggle to unified `$$...$$` delimiters
When converting equations to LaTeX in Microsoft Word or WPS Writer, the add-in SHALL wrap every display/centerline equation in `$$...$$` and every inline equation in `$...$`. An equation SHALL be classified as centerline when it is a native display OMML equation (`oMathPara` / display type) OR when a MathType or inline OMML equation is the sole non-whitespace content of a paragraph that is centered or uses the `MTDisplayEquation` style.

#### Scenario: Centered standalone MathType equation converts to `$$...$$`
- **WHEN** a MathType equation is the sole content (aside from whitespace, tabs, or zero-width joiners) of a centered paragraph and the user invokes Toggle LaTeX
- **THEN** the equation converts to `$$<latex>$$`

#### Scenario: Display OMML or centered standalone OMML converts to `$$...$$`
- **WHEN** an OMML equation is a display equation (`oMathPara` / display type) or stands alone on a centered paragraph and the user invokes Toggle LaTeX
- **THEN** the equation converts to `$$<latex>$$`

#### Scenario: Standalone left-aligned equation or inline equation converts to `$...$`
- **WHEN** a MathType or inline OMML equation either shares a paragraph with prose or other equations, OR stands alone on a left-aligned paragraph, and the user invokes Toggle LaTeX
- **THEN** the equation converts to `$<latex>$`

#### Scenario: Mixed batch of inline and centered MathType and OMML equations
- **WHEN** a user selects a range containing both inline and centered MathType and OMML equations and invokes Toggle LaTeX
- **THEN** each centerline equation converts to `$$<latex>$$` and each inline equation converts to `$<latex>$` in a single batch action

### Requirement: Centerline equations preserve centered alignment after toggling to `$$...$$`
When Toggle LaTeX converts a centerline MathType or display OMML equation into `$$...$$` in Microsoft Word or WPS Writer, the add-in SHALL keep the resulting paragraph centered so display equations remain visually centered and round-trip cleanly.

#### Scenario: Round-trip display LaTeX to MathType and back to LaTeX
- **WHEN** a user toggles `$$x^2 + 1 = 0$$` or `\[x^2 + 1 = 0\]` into a centered MathType equation and then invokes Toggle LaTeX on that equation again
- **THEN** the equation converts back to `$$x^2 + 1 = 0$$` on a centered paragraph

#### Scenario: Display OMML retains centered alignment after replacement
- **WHEN** a native display OMML (`oMathPara`) equation in a paragraph with default left alignment is toggled to LaTeX
- **THEN** the resulting `$$<latex>$$` paragraph is centered rather than snapping back to left alignment

### Requirement: Display layout mutations preserve table structure, document boundaries, undo, and recovery safety
Paragraph splitting, centering, and display delimiter toggling in Microsoft Word and WPS Writer SHALL preserve table end-of-cell markers, final document paragraph marks, continuation font formatting, Word custom undo grouping, and WPS Writer source validation and rollback guarantees.

#### Scenario: Display formula toggled inside a table cell or at document end
- **WHEN** a user toggles a `$$...$$` or `\[...\]` formula (alone or with prose) inside a table cell or on the final paragraph of a document
- **THEN** the equation converts onto a centered paragraph inside that cell or at document end without removing table cell markers or corrupting adjacent cells

#### Scenario: Failed replacement restores original paragraph content and alignment
- **WHEN** inserting or replacing a display equation fails mid-transaction in Word or WPS Writer
- **THEN** recovery restores the original text, unsplit paragraph structure, and paragraph alignment without leaving orphaned paragraph breaks or partial replacements
