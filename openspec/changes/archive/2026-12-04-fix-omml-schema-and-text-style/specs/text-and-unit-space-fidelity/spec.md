# Spec Delta

## MODIFIED Requirements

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
