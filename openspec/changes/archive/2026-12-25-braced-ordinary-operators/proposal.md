# Proposal

## Why

In Vietnamese and European mathematical typography (ISO 80000-2, Vietnamese textbooks, and national exam typesetting), decimal commas (`3,14`), ratios (`2:3`), and ordinary-class operators (`{+}`, `{=}`, `{]}-1; 1{[}`) must render without automatic TeX operator spacing, while list commas (`1, 2, 3`) keep trailing thin space. Today EqnTide drops TeX's braced ordinary grouping (`{,}`, `{;}`, `{:}`, `{+}`, ...) during LaTeX parsing, layout, LaTeX serialization, OMML/MTEF conversion, and Equation canvas typing, causing decimal commas such as `3{,}14` to render with an unwanted gap (`3, 14`) and lose their braces on roundtrip.

## What Changes

- **MathML IR & LaTeX parsing/serialization**: Parse standalone TeX braced single operators (`{,}`, `{.}`, `{;}`, `{:}`, `{+}`, `{-}`, `{=}`, `{\times}`, `{]}`, ...) and `\mathord{...}` into canonical `<mo lspace="0em" rspace="0em">...</mo>` tokens without hijacking command/script argument braces (`x_{+}`, `\frac{+}{2}`, `\sqrt{+}`, `\text{,}`) or adding attributes to already-`Ord` letters/digits (`{a}`, `{1}`). Serialize ordinary `<mo>` tokens back to compact braced LaTeX (`{,}`, `{.}`, `{;}`, `{:}`, `{+}`, `{\times}`) and serialize comma-bearing numeric `<mn>` runs (such as `<mn>3,14</mn>` from Word OMML) as `3{,}14`.
- **Layout & rendering**: Treat `<mo>` tokens with zero `lspace` and `rspace` as `Class::Ord` in `Layout::row` and `class_of_node`, suppressing automatic inter-atom padding and delimiter stretching.
- **OMML (Word / WPS) roundtrip**: Encode ordinary `<mo>` tokens inside `<m:box><m:e><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>...</m:t></m:r></m:e></m:box>` so Word/WPS keep math font metrics without operator spacing, and decode single-operator `<m:box>` elements (without `m:opEmu="1"`) back to `<mo lspace="0em" rspace="0em">`.
- **MTEF (MathType) roundtrip**: Encode ordinary punctuation (`,`, `.`, `;`, `:`) using `TF_TEXT` so real MathType suppresses auto-spacing, while preserving math typefaces for other operators alongside the existing `TeX Input Language` comment. When decoding MTEF without source comments (body-only), decode any isolated `TF_TEXT` `,`, `.`, `;`, or `:` (ignoring `SizeMarker`/`Meta` and not adjacent to another text-mode character) as `<mo lspace="0em" rspace="0em">...</mo>` so MTEF-to-LaTeX always produces `{,}` (and `{.}`, `{;}`, `{:}`) instead of `\text{,}`, while keeping text runs like `\text{a, b!}`, `\text{, }`, and `\text{(c.g.c)}` intact.
- **Equation canvas typing & paste**: Auto-collapse `{` + single spacing operator + `}` on the Equation canvas into an ordinary `<mo>` when typing `}` (preserving literal set braces such as `{y}` and `{1, 2}`), parse braced LaTeX on canvas paste even when no `\` is present, and support `\mathord{...}` in command input.

## Capabilities

### New Capabilities
- `ordinary-math-operators`: TeX-compatible braced ordinary math operators (`{,}`, `{;}`, `{:}`, `{+}`, `{\times}`, `\mathord{...}`, etc.) across MathML IR, LaTeX parsing and serialization, OMML `<m:box>` roundtrips, and MTEF encoding/decoding (including isolated `TF_TEXT` punctuation recovery to `{,}` / `{;}` / `{:}`).

### Modified Capabilities
- `math-box-layout`: Treat `<mo>` atoms carrying zero `lspace` and `rspace` as `Class::Ord` without automatic inter-atom spacing or vertical delimiter stretching.
- `desktop-latex-typing`: Auto-collapse `{<operator>}` on the Equation canvas on closing `}` while preserving literal set braces, parse braced ordinary syntax on canvas paste without requiring `\`, and accept `\mathord{...}` in command input.

## Impact

- `crates/eqntide/src/latex/extensions/` (`mod.rs`, `native.rs`): Standalone braced ordinary operator & `\mathord{...}` parsing with script/command argument-brace disambiguation.
- `crates/eqntide/src/mathml_to_latex/` (`tokens.rs`, `mod.rs`): Canonical braced operator serialization and `<mn>` decimal-comma serialization.
- `crates/eqntide/src/render/layout/` (`row.rs`): `Class::Ord` & non-stretchy treatment for zero-spacing `<mo>`.
- `crates/eqntide/src/omml/` (`encode/mod.rs`, `decode.rs`): `<m:box>` encode/decode for ordinary `<mo>`.
- `crates/eqntide/src/mtef/` (`encode/tokens.rs`, `decode/templates/mod.rs`): `TF_TEXT` encoding for ordinary `,`/`;`/`:` and isolated `TF_TEXT` punctuation decoding to ordinary `<mo>`.
- `crates/eqntide-editor/src/` and `apps/desktop/src/app/keyboard/` (`mod.rs`, `completion.rs`): Canvas auto-collapse for `{<operator>}`, canvas paste detection for `{...}`, and `\mathord` command support.
