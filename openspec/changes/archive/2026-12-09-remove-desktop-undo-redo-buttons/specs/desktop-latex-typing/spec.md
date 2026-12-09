# Spec Delta

## ADDED Requirements

### Requirement: Undo and Redo follow the focused editing surface
Undo and Redo keyboard shortcuts SHALL operate on the existing history of the focused editing surface: equation edits on Equation Canvas and text edits in LaTeX source. Ctrl+Z SHALL undo; Ctrl+Y and Ctrl+Shift+Z SHALL redo. Existing platform modifier conventions and input gating SHALL remain unchanged.

#### Scenario: Undo and Redo on Equation Canvas use equation history
- **WHEN** Equation Canvas has focus and the user presses Ctrl+Z, Ctrl+Y, or Ctrl+Shift+Z
- **THEN** the corresponding Undo or Redo action uses the equation history and synchronizes the resulting equation to LaTeX source as before

#### Scenario: Undo and Redo in LaTeX source use text history
- **WHEN** LaTeX source has focus and the user presses Ctrl+Z, Ctrl+Y, or Ctrl+Shift+Z
- **THEN** the corresponding action uses the source text history without directly dispatching a Canvas Undo or Redo
- **AND** the resulting text follows the existing validation and synchronization process, including preserving invalid drafts for editing

#### Scenario: Switching editing focus selects the corresponding history
- **WHEN** the user switches focus between LaTeX source and Equation Canvas and then invokes Undo or Redo
- **THEN** the action uses the newly focused surface's history without merging the two histories

## MODIFIED Requirements

### Requirement: Active editor surface focus retention across control interactions
The desktop application SHALL remember whether `Equation canvas` or `LaTeX source` most recently held editor focus and restore focus to that exact surface after clicking palette items, sidebar categories, matrix buttons, footer actions, or status bar controls.

#### Scenario: Clicking sidebar, matrix, or footer controls preserves Equation Canvas focus
- **WHEN** the user is typing on the Equation Canvas and clicks a sidebar category tile, palette button, `+ row`/`− row`/`+ col`/`− col`, or output target control
- **THEN** the action applies and keyboard focus immediately returns to the Equation Canvas

#### Scenario: Clicking editor controls while typing in LaTeX source preserves LaTeX focus
- **WHEN** the user is focused in the LaTeX source box and clicks a sidebar category tile, palette item, or output target control
- **THEN** the action applies and keyboard focus returns to the LaTeX source box rather than moving away or clearing focus
