# Proposal

## Why

Equation currently renders a leading `\per` as a negative power even in symbol mode and emits repeated slashes for multiple inverse units. It also rejects valid angles written in minutes or seconds alone, so the same input can differ between Equation and a TeX document.

## What Changes

- Match siunitx symbol mode for named unit factors, including an implicit numerator of one and parentheses around compound denominators.
- Accept omitted degree, minute or second fields while keeping explicit zeros and the original position of each mark.
- Preserve literal slash notation, default reciprocal powers, existing aliases and complete angles. Add reference and conversion cases for these behaviors.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `physics-notation` covers the additional forms of existing unit, quantity and angle commands.

## Impact

The shared Rust measurement parser serves the editor and conversion services. Update the physics fixtures, reference results and user documentation. Existing conversion guarantees apply unchanged. No new commands, public APIs, runtime packages or template changes are needed.
