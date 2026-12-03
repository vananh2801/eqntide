# Spec Delta

## ADDED Requirements

### Requirement: Mixed OMML math run tokenization
When decoding a non-normal-text OMML `<m:r>` math run whose text combines operators, numeric literals, or identifiers (such as `=3`, `+2x`, or `1+2=3`), the OMML decoder SHALL split the run into distinct MathML `<mo>`, `<mn>`, and `<mi>` tokens rather than emitting a single combined `<mi>`, preventing plain-styled (`m:sty="p"`) operator-and-number runs from serializing with spurious `\mathrm{...}` wrappers in LaTeX.

#### Scenario: Plain-styled operator and number run decodes without spurious mathrm
- **WHEN** an OMML equation contains a plain-styled math run `<m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>=3</m:t></m:r>` (for example in `\frac{1}{2}x = 3`)
- **THEN** decoding produces separate `<mo>=</mo>` and `<mn>3</mn>` tokens
- **AND** serializing the equation to LaTeX produces `\frac{1}{2}x=3` without wrapping `=3` in `\mathrm{...}`

#### Scenario: Mixed operator, number, and identifier math run splits cleanly while preserving decimals and named functions
- **WHEN** an OMML equation contains non-normal-text runs such as `3.14`, `=3`, `+2x`, or plain-styled `sin`
- **THEN** `3.14` remains a single `<mn>3.14</mn>`, `sin` remains an upright `<mi mathvariant="normal">sin</mi>` serializing to `\sin`, and mixed runs like `+2x` split into `<mo>+</mo>`, `<mn>2</mn>`, and `<mi>x</mi>`
- **AND** explicit normal-text runs (`<m:nor/>`), standalone spaces, and plain-style runs containing spaces or non-ASCII Latin/Vietnamese letters continue decoding as `<mtext>`
