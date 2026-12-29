## Why
Office paragraph marks can become invisible when Desktop reopens TikZ or equation source. Soft breaks can also extend a TeX comment across commands.

## What Changes
- Normalize logical line breaks for compilation and editing, including existing images.
- Preserve document offsets and source formatting inside equation bodies.

## Capabilities
### New Capabilities
None.

### Modified Capabilities
- `office-tikz-integration` preserves multiline diagrams through Toggle and Edit.
- `mtef-latex-source` retains verified body line breaks for editing.
- `powerpoint-macro-addin` and `wps-slides-addin` return scannable display delimiters for multiline equations.

## Impact
Rust scanner, compiler and Desktop input handling. Word and slide add-ins also need updated replacement logic. Existing metadata remains compatible.
