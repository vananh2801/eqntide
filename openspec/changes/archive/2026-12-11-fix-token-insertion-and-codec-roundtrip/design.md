# Design

## Context

`Editor::canonical_stops` normalizes row boundaries adjacent to tokens to `TokenStart` / `TokenRest` stops on `<mi>` / `<mo>` nodes. Meanwhile `mathml_to_latex` serializes multi-letter alphabetic `<mi>` nodes (outside named functions) as `\mathrm{...}`.

## Decisions

1. **In-place token extension scope (`crates/eqntide-editor/src/editing.rs`)**:
   Limit in-place string insertion in `Editor::insert_text` to `mtext`, `ms`, and numeric `mn` (`ch.is_numeric() || ch == '.'`). Carets sitting on `<mi>` or `<mo>` fall through to `Editor::splice`, which inserts new sibling leaves at leading/trailing edges and splits multi-char tokens cleanly at interior offsets.
2. **Large-operator base unwrapping in LaTeX serialization (`crates/eqntide/src/mathml_to_latex/scripts.rs`)**:
   Add `format_large_operator_base` matching `is_large_operator`'s single-child `"mstyle" | "mrow"` unwrapping loop so `tmSUMOP`/`tmINTOP` operators emitted by MTEF decode serialize as `\bigwedge_{a}^{b}` rather than `{\displaystyle \bigwedge}_{a}^{b}`.
3. **Bold numeric digits in MTEF decode (`crates/eqntide/src/mtef/decode/characters.rs`)**:
   Check `typeface == TF_VECTOR` in the `0x0030..=0x0039` / fraction-digit decode arm and set `mathvariant="bold"`, matching `charmap.rs` encoding and the ASCII letter decode arm.
