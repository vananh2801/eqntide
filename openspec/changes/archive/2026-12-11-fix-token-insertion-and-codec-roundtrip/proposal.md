# Proposal: Fix token-edge text insertion and codec roundtrips

## Why

1. Navigating with `ArrowRight` (or other caret movement) after typing inside a big-operator placeholder or at the end of a row places the canonical caret at a token's trailing edge (`TokenRest` on `<mi>`). `Editor::insert_text` previously appended subsequent typed letters directly into that `<mi>` node, producing multi-character `<mi>` runs that `mathml_to_latex` serialized as `\mathrm{...}` (and similarly merged adjacent `<mo>` operators).
2. Auditing MathType (MTEF) and OMML codecs surfaced two additional roundtrip defects: `tmSUMOP`/`tmINTOP` big operators decoded from MTEF wrapped their operator symbol in `<mstyle mathsize="140%" displaystyle="true">`, causing `mathml_to_latex` to emit `{\displaystyle ...}` around the operator base and break `\limits` on re-parse; and MTEF decoding dropped `mathvariant="bold"` on `TF_VECTOR` numeric digits (`0`–`9`).

## What Changes

- Restrict `Editor::insert_text` in-place token appending to `mtext`, `ms`, and numeric `mn` runs so `<mi>` variables and `<mo>` operators always splice separate token nodes across canonical token-boundary stops.
- Unwrap transparent single-child `<mstyle>`/`<mrow>` wrappers on large-operator bases in `mathml_to_latex` script formatters so MTEF `tmSUMOP`/`tmINTOP` operators serialize cleanly with `\limits`/`\nolimits`.
- Preserve `mathvariant="bold"` when decoding `TF_VECTOR` digit records in MTEF character mapping.

## Capabilities

### Modified Capabilities
- `desktop-canvas-editing`: Typed math variables and operators after arrow navigation onto token boundaries remain separate tokens instead of merging into `\mathrm{...}` identifiers or compound `<mo>` tokens.
- `mtef-decode-fidelity`: Decoded MTEF bold digits (`TF_VECTOR`) retain `mathvariant="bold"` and `tmSUMOP`/`tmINTOP` big operators serialize cleanly to LaTeX without `{\displaystyle ...}` wrappers breaking limit placement.
