# text-and-unit-space-fidelity Specification

## Purpose

Preserves spaces in natural-language text, unit spans, normal-text OMML runs, and standalone space runs across OMML, MathML, MathType MTEF/OLE, and rendered EMF/PNG previews without adding spurious spaces to math variables or numbers.

## Requirements

### Requirement: OMML normal-text and unit-span space preservation
When decoding an OMML run containing normal text, unit labels, or standalone spaces, the decoder SHALL preserve leading, interior, trailing, and space-only ASCII spaces (`U+0020`) and non-breaking spaces (`U+00A0`) as MathML `<mtext>` instead of trimming or discarding them.

#### Scenario: Unit or text run with leading or trailing space preserves spacing
- **WHEN** an OMML equation contains a plain-style or normal-text run such as `" cm"`, `"m "`, `"với "`, or `"khi x"`
- **THEN** decoding produces `<mtext>` retaining the boundary and interior spaces, and converting to MathType emits `TF_TEXT` space records (`0x20`) rather than collapsing adjacent tokens

#### Scenario: Standalone space run between number and unit is preserved
- **WHEN** an OMML equation contains a standalone space run (`" "`) between a number run and a unit run (for example `5` + `" "` + `cm`)
- **THEN** decoding preserves the space run as `<mtext> </mtext>` so MathType conversion and EMF preview retain the gap between `5` and `cm`

#### Scenario: Ordinary math-mode variables and numbers without explicit spaces remain unaffected
- **WHEN** an OMML equation contains ordinary math-mode runs such as `x`, `+`, `1`, or `ab` without normal-text or standalone-space runs
- **THEN** decoding continues to emit standard `<mi>`, `<mo>`, and `<mn>` tokens without introducing extra spaces

### Requirement: Normal-text marking on OMML encoding
When encoding MathML `mtext` into OMML, the encoder SHALL emit `m:nor` without sibling `m:sty` or `m:scr`. It SHALL preserve explicit normal, bold, italic, and bold-italic variants through WordprocessingML run properties. Encoding and decoding these runs SHALL preserve their text, whitespace, and explicit variants.

#### Scenario: Short and space-only text runs roundtrip through OMML as normal text
- **WHEN** a MathML equation containing `<mtext>cm</mtext>`, `<mtext>m </mtext>`, or `<mtext> </mtext>` is encoded to OMML and decoded back
- **THEN** the generated OMML run includes normal-text metadata and uses `xml:space="preserve"` on text with boundary whitespace. Decoding recovers `<mtext>` with its exact text and spaces

#### Scenario: Explicit bold normal text remains bold
- **WHEN** `<mtext mathvariant="bold">với x</mtext>` is encoded to OMML and decoded back
- **THEN** the generated run contains `m:nor` and WordprocessingML bold styling, without `m:sty` or `m:scr`, and decoding retains the bold variant and exact text

#### Scenario: Explicit italic and bold-italic normal text retain their styles
- **WHEN** `mtext` with an explicit `italic` or `bold-italic` variant is encoded to OMML and decoded back
- **THEN** the generated run expresses the corresponding italic or combined bold and italic styling in WordprocessingML properties, and decoding retains that variant and exact text

#### Scenario: Explicit normal text suppresses inherited bold and italic
- **WHEN** `mtext` with `mathvariant="normal"` is encoded to OMML for insertion into a bold or italic text context
- **THEN** its WordprocessingML run properties explicitly disable bold and italic, while its math run properties retain `m:nor` without `m:sty` or `m:scr`

#### Scenario: Styled whitespace survives font and size application
- **WHEN** styled `mtext` containing leading, trailing, or only whitespace is encoded to OMML and receives configured math font and size properties
- **THEN** style properties remain schema-valid, text with boundary whitespace uses `xml:space="preserve"`, and decoding retains the exact text and explicit variant

#### Scenario: Other normal-text variants never mix incompatible math properties
- **WHEN** `mtext` with a script-family variant such as `double-struck` or `bold-script` is encoded to OMML
- **THEN** it remains a normal-text run with `m:nor` and contains neither sibling `m:sty` nor `m:scr`

### Requirement: Space-only and single-letter-plus-space `<mtext>` fidelity in MTEF and rendering
When encoding `<mtext>` to MTEF or laying it out for EMF/PNG rendering, the system SHALL preserve space-only `<mtext>` elements and single-character units followed by spaces via text-font spacing rather than dropping spaces or reclassifying them as math operators.

#### Scenario: Space-only text survives MTEF encoding and EMF preview rendering
- **WHEN** an equation contains `<mtext> </mtext>` (from OMML, `\text{ }`, or Space typed in a canvas text span) and is converted to MathType OLE/MTEF with an EMF preview
- **THEN** MTEF contains a `TF_TEXT` space character record (`0x20`) and the rendered EMF layout advances horizontally by the text space width

#### Scenario: Single-letter unit with trailing space renders as text with space
- **WHEN** an equation contains `<mtext>m </mtext>` or `<mtext>s </mtext>`
- **THEN** layout rendering draws the unit in the text font and preserves the trailing space advance width rather than treating it as a trimmed symbol operator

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

### Requirement: Literal text in the MTEF body
EqnTide SHALL preserve ordinary literal text in MTEF independently of source comments, including Vietnamese letters, digits, punctuation, delimiters, spaces and ASCII operators. Adjacent mathematical content SHALL retain its own semantics.

#### Scenario: Mixed literal runs
- **WHEN** a single text run containing "(c.g.c)", "a, b!", "2026", "a+b=c", "50%", "10 cm" or "2025-2026" is encoded and decoded without source comments
- **THEN** the entire run remains text with the same literal characters, including the ASCII hyphen and percent sign

#### Scenario: Vietnamese text after math
- **WHEN** an equation ending in \text{ (điều kiện 1)} or \text{ Bước 1} is saved to MTEF and reopened in EqnTide without source comments
- **THEN** the leading space, accents, inner spaces, digits and punctuation survive inside a single text group
- **AND** the preceding math remains outside the text group
