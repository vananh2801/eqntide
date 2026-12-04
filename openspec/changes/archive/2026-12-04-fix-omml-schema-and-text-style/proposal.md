# Proposal

## Why

Commit `6adbaa3` corrected invalid OMML normal-text properties, empty matrices, and MathType shape identifier collisions. Related encoder paths still emit incomplete limit objects or oversized matrices, while the normal-text fix discards explicit bold and italic styling; these gaps need regression coverage before further Word-compatible output is relied on.

## What Changes

- Encode childless `mover` and `munder` nodes with the required empty base and limit arguments instead of incomplete OMML objects.
- Reject matrices exceeding OMML's 256-row or 64-column limits without truncating content or returning invalid XML; retain valid empty-matrix normalization.
- Preserve explicit normal, bold, italic, and bold-italic normal-text styles through schema-valid WordprocessingML run properties and OMML decoding, retaining exact text and whitespace.
- Add focused encoder, roundtrip, and conversion-path regression coverage alongside the existing compatibility tests.

## Capabilities

### New Capabilities

- `omml-structural-validity`: Required argument structure for empty limit objects and supported matrix dimensions in generated OMML.

### Modified Capabilities

- `text-and-unit-space-fidelity`: Clarify schema-valid normal-text marking and preserve explicit text styling without mixing `m:nor` with `m:sty` or `m:scr`.

## Impact

- Core OMML encoder modules `src/omml/encode/{accents,mod,font}.rs`, decoder `src/omml/decode.rs`, and their focused tests.
- Shared consumers include snippet conversion, Flat OPC, PPTX generation, and DOCX conversion when encoding MathML to OMML. Existing error propagation and per-equation isolation remain the integration mechanism.
- Oversized matrices that previously returned invalid OMML will return a conversion error. No new dependencies or public API signatures are planned.
- Outside scope: additional shape-ID allocation changes, arbitrary MathML validation, other codecs' size policies, desktop matrix UI restrictions, release packaging, and a general OOXML validation framework.
