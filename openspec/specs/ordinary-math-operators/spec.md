# ordinary-math-operators Specification

## Purpose

Defines TeX-compatible braced ordinary math operators (`{,}`, `{.}`, `{;}`, `{:}`, `{+}`, `{-}`, `{=}`, `{\times}`, `{]}`, and `\mathord{...}`) across MathML, LaTeX, OMML, and MTEF so punctuation, relations, binary operators, and delimiters can suppress automatic mathematical spacing consistently across every supported format.

## Requirements

### Requirement: Canonical MathML representation for ordinary math operators
The system SHALL represent a TeX ordinary-class operator (any single mathematical operator, punctuation including `.`, relation, binary operator, or delimiter forced to `Ord` class) in MathML as a single `<mo>` token carrying zero horizontal spacing attributes (`lspace="0em" rspace="0em"`). Letters and digits that are already `Ord` class by default (`{a}`, `{1}`) SHALL NOT gain redundant zero-spacing attributes when enclosed in braces.

#### Scenario: Braced single spacing operators parse to zero-spacing `<mo>` tokens
- **WHEN** LaTeX input contains standalone braced single operators such as `3{,}14`, `1{.}000`, `a{;}b`, `2{:}3`, `a{+}b`, `a{-}b`, `a{=}b`, `a{\times}b`, or `{]}-1; 1{[}`
- **THEN** parsing produces a single `<mo lspace="0em" rspace="0em">` token for each braced operator (`,`, `.`, `;`, `:`, `+`, `−`, `=`, `×`, `]`, `[`)

#### Scenario: `\mathord{...}` parses identically to braced single operators
- **WHEN** LaTeX input contains `\mathord{,}`, `\mathord{.}`, `\mathord{:}`, `\mathord{+}`, or `\mathord{\times}`
- **THEN** parsing produces the same `<mo lspace="0em" rspace="0em">` token as `{,}`, `{.}`, `{:}`, `{+}`, or `{\times}`

#### Scenario: Command and script argument braces are never misclassified as ordinary-operator braces
- **WHEN** LaTeX input contains braces acting as command or script arguments such as `x_{+}`, `x_{,}`, `x^{,}`, `\frac{+}{2}`, `\sqrt{+}`, `\sqrt[3]{+}`, `\mathbf{+}`, or `\text{,}`
- **THEN** parsing preserves standard operator or text semantics without adding `lspace="0em" rspace="0em"`
- **AND** nested ordinary braces inside a script argument (`x^{{+}}`, `x_{{,}}`, `x^{3{,}14}`) and braced operators immediately following zero-argument commands (`\alpha{,}x`, `\pi{,}14`, `\Delta{:}2`, `\sin{+}x`, `x\leq{,}1`) still parse as `<mo lspace="0em" rspace="0em">`

#### Scenario: Already-ordinary braced tokens do not acquire redundant attributes
- **WHEN** LaTeX input contains `{a}` or `{1}`
- **THEN** parsing produces ordinary `<mi>` or `<mn>` tokens without redundant zero-spacing braces on re-serialization

### Requirement: Canonical LaTeX serialization for ordinary operators and comma decimals
When serializing MathML to LaTeX, an `<mo>` token whose `lspace` and `rspace` are both zero SHALL serialize as compact braced LaTeX (`{,}`, `{;}`, `{:}`, `{+}`, `{-}`, `{=}`, `{\times}`) with no spurious inner whitespace. Numeric `<mn>` tokens containing a decimal comma (such as `<mn>3,14</mn>` decoded from OMML) SHALL serialize the comma as `{,}` (producing `3{,}14`).

#### Scenario: Zero-spacing `<mo>` tokens roundtrip to compact braced LaTeX
- **WHEN** MathML containing `<mo lspace="0em" rspace="0em">` for `,`, `;`, `:`, `+`, `−`, `=`, `×`, or `]` is serialized to LaTeX
- **THEN** serialization emits `{,}`, `{;}`, `{:}`, `{+}`, `{-}`, `{=}`, `{\times}`, and `{]}` without padding spaces inside the braces

#### Scenario: Comma-bearing `<mn>` tokens serialize decimal commas as `{,}`
- **WHEN** MathML contains `<mn>3,14</mn>` (for example from decoding a Word OMML decimal run)
- **THEN** serialization emits `3{,}14` so re-parsing in LaTeX preserves zero spacing after the decimal comma

### Requirement: OMML `<m:box>` roundtrip for ordinary math operators
When encoding an `<mo>` with zero `lspace` and `rspace` to OMML, the encoder SHALL wrap its plain-styled math run inside an `<m:box>` object without `m:opEmu` (`<m:box><m:e><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>...</m:t></m:r></m:e></m:box>`). When decoding an OMML `<m:box>` without `m:opEmu="1"` whose `<m:e>` contains a single spacing operator token, the decoder SHALL emit `<mo lspace="0em" rspace="0em">...</mo>`.

#### Scenario: Ordinary operators roundtrip through OMML via `<m:box>`
- **WHEN** equations containing `3{,}14`, `1{.}000`, `2{:}3`, `a{;}b`, `a{+}b`, `a{\times}b`, or `{]}-1; 1{[}` are encoded to OMML and decoded back to MathML and LaTeX
- **THEN** OMML wraps each ordinary operator in `<m:box><m:e><m:r>...</m:r></m:e></m:box>` using math style (`m:sty="p"`, not `m:nor`)
- **AND** decoding restores `<mo lspace="0em" rspace="0em">` and serializes back cleanly without losing ordinary braces

#### Scenario: Multi-token or operator-emulator `<m:box>` elements retain existing behavior
- **WHEN** an OMML `<m:box>` wraps multiple tokens or sets `<m:opEmu m:val="1"/>`
- **THEN** decoding unwraps its children without forcing zero-spacing ordinary attributes onto inner operators

### Requirement: MTEF ordinary punctuation encoding and isolated `TF_TEXT` recovery
When encoding an ordinary `<mo>` to MTEF 5.0, ASCII `,`, `.`, `;`, and `:` SHALL encode under `TF_TEXT`, while other ordinary operators keep native math typefaces with the `TeX Input Language` comment. When decoding MTEF without source comments, any isolated `TF_TEXT` `,`, `.`, `;`, or `:` with no embellishments and no adjacent text-mode character (ignoring size markers and metadata) SHALL decode as `<mo lspace="0em" rspace="0em">`, producing `{,}`, `{.}`, `{;}`, and `{:}` in LaTeX.

#### Scenario: Isolated `TF_TEXT` comma in MTEF decodes to `{,}` without source comments
- **WHEN** an MTEF equation contains a `,` record encoded in `TF_TEXT` standing alone between math records (such as `3` + `TF_TEXT ','` + `14`, `x` + `TF_TEXT ','` + `y`, or with `SizeMarker` records adjacent to it) and is decoded to MathML and LaTeX without a `TeX Input Language` comment
- **THEN** decoding produces `<mo lspace="0em" rspace="0em">,</mo>` rather than `<mtext>,</mtext>`
- **AND** converting to LaTeX produces `3{,}14` / `x{,}y` (never `3\text{,}14`)

#### Scenario: Ordinary punctuation inside equations with Vietnamese text survives MTEF roundtrip
- **WHEN** an equation such as `\text{giá trị }3{,}14` (which cannot store an ASCII `TeX Input Language` comment) is encoded to MTEF and decoded back to MathML and LaTeX
- **THEN** the leading text remains `\text{giá trị }` and the decimal comma between `3` and `14` decodes as `<mo lspace="0em" rspace="0em">,</mo>` serializing to `3{,}14`

#### Scenario: Punctuation inside literal text runs remains `<mtext>`
- **WHEN** an MTEF equation encodes `\text{a, b!}`, `\text{, }`, or `\text{(c.g.c)}` where `,`, `;`, or `:` is adjacent to another text-mode character (including a `TF_TEXT` space)
- **THEN** decoding keeps the punctuation inside `<mtext>` and serializes it as part of the enclosing `\text{...}` run rather than emitting `{,}`

#### Scenario: Decimal commas inside `<mn>` runs from Word OMML encode as `TF_TEXT` in MTEF
- **WHEN** `<mn>3,14</mn>` (decoded from a Word OMML decimal run) is encoded to MTEF and decoded without source comments
- **THEN** the comma encodes under `TF_TEXT` and decodes back to `<mo lspace="0em" rspace="0em">,</mo>` (`3{,}14`), while `<mn>3.14</mn>` keeps `.` as `TF_SYMBOL` (`3.14`)

#### Scenario: Ordinary binary and relational operators roundtrip via verified MTEF source comments
- **WHEN** an ASCII equation such as `a{+}b`, `a{=}b`, or `a{\times}b` is saved to MTEF and reopened in EqnTide
- **THEN** the binary body preserves native MathType math glyphs and the verified `TeX Input Language` comment restores `{+}`, `{=}`, and `{\times}`
