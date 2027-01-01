# Proposal

## Why

Equations copied from physics documents can lose vector accents, bold product signs or the inline layout of starred derivatives. These forms need consistent editing and export.

## What Changes

- Support `\va`, `\vu`, their starred variants, `\vdot`, `\cross`, `\dv*` and `\pdv*` alongside ordinary math and stacked derivatives.
- Use the existing package signatures in completion, compare real TeX output and test editable conversion including loss of original source.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `physics-notation` extends the existing offline subset with physics vectors and inline derivatives.

## Impact

Update the shared operator expansion and completion recipes, physics fixtures and authoring documentation. Keep existing document formats, APIs and runtime dependencies.
