# Proposal

## Why

Authors need to report measured values with separate uncertainties and repeat a unit across a range or list. Equation currently accepts only individual numbers and quantities with compact errors.

## What Changes

- Accept compact uncertainties with local `uncertainty-mode=separate` and explicit compact mode. Add `\numrange`, `\qtyrange`, `\numlist`, `\qtylist` and the ordinary braced forms of legacy `\SIrange` and `\SIlist`.
- Use the existing package signatures in completion, compare real TeX output and test editable conversion including loss of original source.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `physics-notation` extends the existing offline subset with measurement uncertainty, ranges and lists.

## Impact

Update the shared number parser and unit argument detection, physics fixtures and authoring documentation. Keep existing document formats, APIs and runtime dependencies.
