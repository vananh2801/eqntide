# Spec Delta

## ADDED Requirements

### Requirement: Toggle LaTeX protects formulas inside complete tikzpicture blocks across all four Office and WPS hosts
**Toggle LaTeX** in Word, PowerPoint, WPS Writer, and WPS Presentation SHALL skip delimited expressions inside complete `\begin{tikzpicture}...\end{tikzpicture}` blocks and SHALL NOT convert full or partial `tikzpicture` selections as bare LaTeX. Protection SHALL cover `Ctrl+A`, highlights, carets inside TikZ, and `EqnTideTikZSource` boxes while keeping outer formulas, **Toggle TikZ**, and non-TikZ fast paths unchanged.

#### Scenario: Ctrl+A Toggle LaTeX converts outer formulas and leaves tikzpicture intact across all four hosts
- **WHEN** a document or slide text frame contains `Before $a$`, a `\begin{tikzpicture}` block with `\node at (0,0) {$x^2$};`, and `After $b$`, and the user selects all (`Ctrl+A`) and invokes **Toggle LaTeX** in Word, PowerPoint, WPS Writer, or WPS Presentation
- **THEN** `$a$` and `$b$` convert to equations
- **AND** `\node at (0,0) {$x^2$};` inside `tikzpicture` remains untouched so subsequent **Toggle TikZ** succeeds

#### Scenario: Collapsed caret inside a multiline tikzpicture block does not toggle formulas
- **WHEN** the user places a collapsed caret inside `$x^2$` on a paragraph within a multiline `\begin{tikzpicture}...\end{tikzpicture}` block (including blocks containing blank lines or inside a floating `EqnTideTikZSource` text box) and invokes **Toggle LaTeX**
- **THEN** the add-in leaves the `tikzpicture` code untouched and converts no equation

#### Scenario: Partial selection inside or crossing a tikzpicture boundary protects TikZ content
- **WHEN** the user highlights only `\node at (0,0) {$x^2$};` inside a `tikzpicture` block, or highlights from an outer formula `$a$` partway into a `tikzpicture` block, and invokes **Toggle LaTeX**
- **THEN** any outer formula fully inside the selection converts normally
- **AND** no formula or line inside the `tikzpicture` block is converted as delimited or bare LaTeX

#### Scenario: Caret and selections outside tikzpicture remain unchanged
- **WHEN** a story or text frame contains a `tikzpicture` block elsewhere (or contains no `tikzpicture`) and the user toggles a formula outside `tikzpicture` via selection or collapsed caret
- **THEN** the outer formula converts identically to existing behavior without corrupting the `tikzpicture` block
