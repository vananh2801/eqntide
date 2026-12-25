# Tasks

## 1. MathML IR, LaTeX Parsing, and LaTeX Serialization

- [x] 1.1 Add shared ordinary-operator MathML helpers (detecting `<mo>` with zero `lspace` and `rspace`, checking non-`Ord` single operator characters, and applying canonical `lspace="0em" rspace="0em"`) in `crates/eqntide/src/mathml.rs` (or `symbols/mod.rs`), and verify unit tests pass for zero-length parsing (`0`, `0em`, `0pt`, `0px`, `0mu`) and `Ord` exclusions.
- [x] 1.2 Implement standalone `{<operator>}` parsing in `crates/eqntide/src/latex/extensions/mod.rs` and `\mathord{...}` parsing in `crates/eqntide/src/latex/extensions/native.rs` while disambiguating command/script argument braces (`x_{+}`, `x_{,}`, `\frac{+}{2}`, `\sqrt{+}`, `\sqrt[3]{+}`, `\mathbf{+}`, `\text{,}`) from standalone ordinary braces (`3{,}14`, `a{;}b`, `2{:}3`, `a{+}b`, `a{\times}b`, `{]}-1; 1{[}`, `x^{{+}}`), and verify `cargo test -p eqntide latex` passes with tests for all cases.
- [x] 1.3 Update `crates/eqntide/src/mathml_to_latex/tokens.rs` and `crates/eqntide/src/mathml_to_latex/mod.rs` to serialize ordinary `<mo>` tokens as compact braced LaTeX (`{,}`, `{;}`, `{:}`, `{+}`, `{-}`, `{=}`, `{\times}`, `{]}` with no inner spaces) and serialize comma-bearing `<mn>` decimal runs (such as `<mn>3,14</mn>`) as `3{,}14`, and verify `cargo test -p eqntide mathml_to_latex` passes.

## 2. Box Layout and Visual Rendering

- [x] 2.1 Update `Layout::row`, `Layout::atoms_mo`, and `Layout::class_of_node` in `crates/eqntide/src/render/layout/row.rs` to classify zero-spacing `<mo>` tokens as `Class::Ord` with stretching disabled, and verify `cargo test -p eqntide render::layout` passes with spacing measurements proving zero gap around `{,}`, `{;}`, `{:}`, `{+}`, `{=}` while unbraced `,`, `;`, `:`, `+`, `=` keep standard TeX spacing.

## 3. OMML (Word / WPS) Roundtrip

- [x] 3.1 Update `crates/eqntide/src/omml/encode/mod.rs` to wrap ordinary `<mo>` tokens in `<m:box><m:e><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>...</m:t></m:r></m:e></m:box>` and update `crates/eqntide/src/omml/decode.rs` to decode single-operator `<m:box>` elements (without `m:opEmu="1"`) back to `<mo lspace="0em" rspace="0em">`, while preserving existing behavior for multi-token or `opEmu="1"` boxes; verify `cargo test -p eqntide omml` passes with full LaTeX <-> OMML <-> LaTeX roundtrip tests.

## 4. MTEF (MathType) Encoding and Isolated `TF_TEXT` Recovery

- [x] 4.1 Update `crates/eqntide/src/mtef/encode/tokens.rs` so ordinary `<mo>` tokens for `,`, `;`, and `:` encode under `TF_TEXT` while other ordinary operators retain native math typefaces alongside `TeX Input Language` comments, and verify MTEF binary record assertions pass in `cargo test -p eqntide mtef::encode`.
- [x] 4.2 Update `crates/eqntide/src/mtef/decode/templates/mod.rs` (`convert_objs`) so any isolated `TF_TEXT` `,`, `;`, or `:` character record with no embellishments and no adjacent text-mode character (ignoring `SizeMarker`/`Meta`) decodes to `<mo lspace="0em" rspace="0em">`, guaranteeing body-only MTEF-to-LaTeX produces `{,}` (and `{;}`, `{:}`) even without source comments (including equations with Vietnamese text) while preserving `\text{a, b!}`, `\text{, }`, and `\text{(c.g.c)}`; verify `cargo test -p eqntide mtef::decode` passes.

## 5. Desktop Equation Canvas Typing, Paste, and Command Input

- [x] 5.1 Add an undoable ordinary-operator collapse helper in `crates/eqntide-editor/` (or `apps/desktop/src/app/keyboard/mod.rs`) triggered when typing `}` on the Equation canvas immediately after literal `<mo>{</mo>` and a single non-`Ord` math `<mo>` token (whether typed or inserted via `\command`), preserving literal `{y}` and `{1, 2}` set notation; verify `cargo test -p eqntide-editor` and `cargo test -p eqntide-desktop canvas_input` pass.
- [x] 5.2 Update Equation canvas paste handling in `apps/desktop/src/app/keyboard/mod.rs` to parse pasted text containing `{` and `}` as LaTeX (falling back to `insert_text` on parse error when no `\` is present) and support `\mathord{...}` in the inline command popup (`apps/desktop/src/commands.rs`), and verify desktop tests cover pasting `3{,}14`, typing `3{,}14` / `2{:}3` / `a{+}b` / `a{\times}b`, and committing `\mathord{,}`.

## 6. Workspace Verification

- [x] 6.1 Run full EqnTide precommit verification (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and verify zero warnings or failures across all crates.
- [x] 6.2 Generate a sample `.docx` containing `3{,}14`, `2{:}3`, `a{;}b`, `a{+}b`, and `\text{giá trị }3{,}14` (both OMML and MathType OLE/MTEF) to visually verify spacing in Word/WPS and MathType as well as EqnTide rendered output.
