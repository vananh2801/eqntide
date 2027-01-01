# Proposal

## Why

Teachers can enter individual units, vectors and scripts in EqnTide, but importing a LaTeX worksheet with package commands often requires rewriting formulas. Students and researchers also need those equations to remain editable when they move between LaTeX, Word, MathType and EMF.

## What Changes

- Start with secondary-school quantities, units, decimal commas, uncertainties, angles, scientific notation and common equations. Extend the same native parser to derivatives, vector calculus, Dirac notation and nuclear equations.
- Support documented forms from `siunitx`, `physics`, `bm`, `braket` and `mhchem` alongside existing standard, AMS and `mathtools` notation. Compare supported forms with the actual packages. Keep equation conversion offline without a TeX installation.
- Require each supported form to survive conversion as editable math. Normalize existing and new equation aliases on LaTeX export and in verified MathType and EMF source. Keep distinct commands where representable. Generate equivalent canonical LaTeX from OMML or when source is unavailable or stale.
- Preserve verified commands on canvas entry and paste. Keep general vector export available when MTEF cannot represent unrelated math.
- Register the additional commands and aliases in the existing Equation catalog. Use the same parser, source tracking, undo history and conversion services for every expression, including mixed mathematical and physical notation. Give local TikZ signatures priority over imported suggestions.
- Provide Equation completion and consistent diagnostics for unsupported input. Keep the existing palette and shortcut assignments unchanged.
- Load available alias providers in the built-in TikZ template. Resolve overlapping names and preserve user definitions in compatibility output. Keep completion literal and leave the drawing library and compilation tools unchanged.

## Capabilities

### New Capabilities

- `physics-notation` covers supported package commands, argument syntax, unit typography and notation.
- `physics-equation-conversion` covers editable conversion, source recovery and visual fidelity across the four formats.

### Modified Capabilities

- `latex-command-standardization` adds deterministic resolution of conflicting package names and portable fallback expressions.
- `desktop-latex-typing` adds context-sensitive completion and validation for physics input.
- `desktop-tikz-editor` extends literal package completions for physics and supplies a conflict-safe default template.

## Impact

The core parser, catalog, serializer, OMML and MTEF codecs, renderer, editor and desktop share the new behavior. Exercise service, bridge, Office and DOCX conversion paths without changing their protocols or introducing private OMML metadata. TeX packages are reference-test dependencies only for equation support. Existing TikZ compilation requirements remain unchanged.
