# Tasks

## 1. Editor Token-Edge Insertion

- [x] 1.1 Restrict `Editor::insert_text` in `crates/eqntide-editor/src/editing.rs` to extend only `mtext`, `ms`, and numeric `mn` tokens in place so `<mi>` and `<mo>` splice new nodes across token-boundary stops.
- [x] 1.2 Add regression tests in `crates/eqntide-editor/src/tests/editing_cases.rs` and `apps/desktop/src/app/tests/canvas_input_tests/editing_cases.rs` covering `ArrowRight` in big-operator placeholders and token edges.

## 2. MTEF / LaTeX Codec Fidelity

- [x] 2.1 Unwrap transparent single-child `<mstyle>`/`<mrow>` wrappers on large-operator bases in `crates/eqntide/src/mathml_to_latex/scripts.rs` (`format_large_operator_base`).
- [x] 2.2 Preserve `mathvariant="bold"` for `TF_VECTOR` numeric digits in `crates/eqntide/src/mtef/decode/characters.rs`.
- [x] 2.3 Add cross-format roundtrip tests in `crates/eqntide/tests/cross_conversion.rs` (`bug8_sumop_intop_bold_digits_and_single_mi_bigop_bodies_roundtrip`) and verify all workspace checks pass.
