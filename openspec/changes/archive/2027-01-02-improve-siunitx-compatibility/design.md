# Design

## Context

In `crates/eqntide/src/latex/extensions/units.rs`, the formatter chooses the separator before seeing later factors. In `measurement.rs`, every angle slot goes through numeric validation. Both paths expand into ordinary editable math before conversion.

## Goals / Non-Goals

Keep the correction local to these shared expansions. Preserve the existing limits, spelling, option scope and source verification rules. Exclude additional commands, range syntax, new units, angle conversion and changes to TikZ packages.

## Decisions

1. Buffer at most 64 parsed factors with their symbols, powers and separator information. For named units in symbol mode, apply each `\per` to its next factor and group by resulting exponent sign. Emit upright products with thin gaps, positive denominator powers and one slash as specified in the delta. A streaming slash replacement cannot put later numerator factors back in position.
2. Keep the existing formatting order for default and explicit power mode. Preserve literal slash input and existing mixed syntax on their current path. Reinterpreting literal separators as package commands could change saved equations.
3. Split angles by semicolon and check the original slot index before skipping trimmed blanks. Apply the existing decimal formatter to each populated slot and attach the corresponding degree or prime mark. Reject an empty result. Filtering blanks before indexing would turn seconds into degrees.

## Risks / Trade-offs

- A changed expansion may invalidate stored source verification. Exercise older bodies and preserve their editable structure when verification fails.
- Prime normalization can merge adjacent marks. Check each field after source-free conversion and compare with siunitx reference output.
- The grouping step adds bounded storage. Retain the current factor, exponent and argument limits and reject dangling separators.

## Migration Plan

No saved data migration is needed. Existing bodies remain authoritative. Reverting the parser changes restores previous input behavior.
