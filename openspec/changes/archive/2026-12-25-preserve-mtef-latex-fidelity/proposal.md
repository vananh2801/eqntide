# Proposal

## Why

Reopening an equation can split \text{(c.g.c)}, discard explicit italics, or break one bold expression into several commands. Insert Equation and Edit Equation should retain the same editable LaTeX whether users type source, work on the canvas, or use the palette.

## What Changes

- Preserve literal punctuation, numbers, spaces and Vietnamese text in the MTEF body.
- Save current LaTeX in the MathType TeX Input Language comment on both insert and edit, including direct input, Toggle LaTeX and batch conversions producing MTEF.
- Restore verified source with its formatting boundaries. Regenerate after edits and fall back to the equation body when source is missing or unreliable.
- Keep OLE and embedded preview data consistent.

## Capabilities

### New Capabilities

- `mtef-latex-source` covers source selection, storage and recovery across equation workflows.

### Modified Capabilities

- `text-and-unit-space-fidelity` extends MTEF text preservation to mixed literal runs.

## Impact

Affects core conversion, desktop editing, bridge sessions, Office/WPS packaging and CLI batch output. Existing equations remain readable. External MathType rendering of Vietnamese is outside scope.
