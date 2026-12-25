# Spec Delta

## ADDED Requirements

### Requirement: Zero-spacing ordinary classification for explicit `<mo>` atoms
When an `<mo>` element specifies zero horizontal spacing on both sides (both `lspace` and `rspace` parse to `0`, such as `lspace="0em" rspace="0em"` or `lspace="0" rspace="0"`), `Layout::row`, `Layout::atoms_mo`, and `Layout::class_of_node` SHALL classify that atom as `Class::Ord` rather than its default symbol class (`Punct`, `Bin`, `Rel`, `Open`, or `Close`), and SHALL disable vertical delimiter stretching for that atom.

#### Scenario: Ordinary decimal comma and semicolon omit trailing thin space
- **WHEN** `3{,}14` (`<mn>3</mn><mo lspace="0em" rspace="0em">,</mo><mn>14</mn>`) and `a{;}b` are laid out in `MathContext::DISPLAY` or `MathContext::TEXT`
- **THEN** zero horizontal gap is inserted before or after the `,` / `;` glyph, whereas plain `3,14` (`<mo>,</mo>`) retains the standard `3/18 em` trailing `Punct` spacing

#### Scenario: Ordinary colon, binary operators, and relations omit surrounding spacing
- **WHEN** `2{:}3`, `a{+}b`, `a{-}b`, and `a{=}b` are laid out in `MathContext::DISPLAY` or `MathContext::TEXT`
- **THEN** zero horizontal gap is inserted on either side of `:`, `+`, `−`, or `=`, and the total row width equals the sum of glyph advances

#### Scenario: Ordinary bracket delimiters suppress both fence stretching and `Bin` downgrade distortion
- **WHEN** `{]}-1; 1{[}` is laid out in `MathContext::DISPLAY`
- **THEN** `{]}` and `{[}` render at natural unstretched glyph height as `Class::Ord` atoms without distorting spacing rules of ordinary symbols

### Requirement: Single-character `<mtext>` tokens retain text-font ordinary layout
Every non-whitespace `<mtext>` token—including single-character punctuation or operator text such as `<mtext>,</mtext>`, `<mtext>:</mtext>`, `<mtext>;</mtext>`, or `<mtext>+</mtext>`—SHALL be laid out in `Layout::row` as a `Class::Ord` text atom with `Face::Text` (or `Face::Number`/`Face::VectorMatrix` as styled) and full `char_count + 1` caret stops, rather than delegating to math operator spacing.

#### Scenario: Single-character text punctuation renders without automatic math spacing
- **WHEN** `1\text{,}21`, `2\text{:}3`, `a\text{;}b`, or `a\text{+}b` is laid out for canvas, PNG, or EMF preview
- **THEN** zero automatic `Punct`, `Rel`, or `Bin` padding is inserted around the `<mtext>` glyph, and the `<mtext>` hit region emits two caret stops
