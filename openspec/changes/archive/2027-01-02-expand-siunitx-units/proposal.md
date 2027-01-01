# Proposal

## Why

The unit vocabulary omits symbols used in nuclear physics, lighting, radiation measurements and everyday durations. Missing entries affect parsing and suggestions together.

## What Changes

- Add `\femto`, `\hecto`, `\tera`, `\lux`, `\lumen`, `\becquerel`, `\gray`, `\sievert`, `\tonne` and `\day` in unit arguments, including their case-sensitive symbols.
- Use the existing package signatures in completion, compare real TeX output and test editable conversion including loss of original source.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `physics-notation` extends the existing offline subset with additional SI prefixes and units.

## Impact

Update the shared unit catalog, physics fixtures and authoring documentation. Keep existing document formats, APIs and runtime dependencies.
