## ADDED Requirements

### Requirement: Bold digits and custom big-operator limits preserve semantics across MTEF roundtrips
When decoding MTEF streams, numeric digits encoded with `TF_VECTOR` SHALL retain `mathvariant="bold"`, and `tmSUMOP`/`tmINTOP` large operators wrapped in single-child `<mstyle>` elements SHALL serialize to LaTeX without wrapping the operator base in `{\displaystyle ...}`.

#### Scenario: Bold digits survive MTEF and OMML roundtrips
- **WHEN** `\mathbf{x^{2}+2}` is encoded to MTEF and decoded back to MathML, OMML, and LaTeX
- **THEN** every decoded numeric `<mn>` token retains `mathvariant="bold"`

#### Scenario: Custom MTEF big operators preserve limit placement across LaTeX re-parse
- **WHEN** `\bigwedge\limits_{a}^{b} P`, `\bigwedge\nolimits_{a}^{b} P`, and `\bigoplus\limits_{i=1}^{n} A_{i}` roundtrip through MTEF, `mathml_to_latex`, and `parse_latex_to_mathml`
- **THEN** the exported LaTeX omits `{\displaystyle ...}` wrappers around the operator and re-parses stacked `<munderover>` vs side `<msubsup>` limits faithfully
