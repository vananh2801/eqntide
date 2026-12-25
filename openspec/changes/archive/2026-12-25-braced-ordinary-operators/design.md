# Design

## Context

See [proposal.md](proposal.md) for motivation and affected surfaces.

EqnTide uses MathML (`MathNode`) as its single intermediate representation across LaTeX parsing (`crates/eqntide/src/latex/`), box layout (`crates/eqntide/src/render/layout/`), LaTeX serialization (`crates/eqntide/src/mathml_to_latex/`), OMML conversion (`crates/eqntide/src/omml/`), MTEF conversion (`crates/eqntide/src/mtef/`), and the interactive desktop editor (`crates/eqntide-editor/` and `apps/desktop/`).

Currently:
- `latex/extensions/mod.rs` only intercepts `{\displaystyle ...}`, `{\textstyle ...}`, and `{a \atop b}`; all other `{...}` groups pass to `latex2mathml`, which drops ordinary-class semantics.
- `render/layout/row.rs` classifies `<mo>` solely via `symbols::class_of(ch)`, so `,` and `;` always receive `Punct` trailing thin space (`3/18 em`), `:` and relations receive `Rel` thick space (`5/18 em`), and binary operators receive `Bin` medium space (`4/18 em`).
- `omml/decode.rs` unwraps `<m:box>` unconditionally, while `omml/decode/runs.rs` merges `3,14` into `<mn>3,14</mn>` which `mathml_to_latex` exports as plain `3,14`.
- `mtef/encode/tokens.rs` encodes all `<mo>` via `TF_SYMBOL`, and `mtef/decode/characters.rs` decodes all `is_textmode` characters (including an isolated `TF_TEXT` comma) as `<mtext>`.
- `apps/desktop/src/app/keyboard/mod.rs` treats `{` outside LaTeX command groups as literal `<mo>{</mo>` (protected by an existing test for `{y}` set notation) and only parses pasted canvas text as LaTeX when it contains `\`.

## Goals / Non-Goals

**Goals:**
- Model TeX ordinary-class operators uniformly via a single standard MathML leaf representation so caret navigation, selection, layout, serialization, OMML, and MTEF share one source of truth.
- Follow TeX's general `{X}` / `\mathord{X}` semantics across punctuation, relations, binary operators, and delimiters without corrupting script/command argument braces or literal set braces.
- Preserve zero-space rendering in real Word/WPS (via OMML `<m:box>`) and real MathType (via `TF_TEXT` for `,`, `;`, `:`), while guaranteeing isolated `TF_TEXT` commas/semicolons/colons in MTEF always decode back to `{,}` / `{;}` / `{:}` in LaTeX even without source comments.
- Make typing `{,}`, `{:}`, `{+}`, `{\times}` effortless on both the LaTeX source box and the Equation canvas.

**Non-Goals:**
- Changing TeX default spacing for unbraced `3,14` in LaTeX mode (`icomma`-style context-dependent comma spacing is out of scope; explicit `{,}` follows standard TeX).
- Supporting arbitrary multi-token subformulas inside `{...}` as opaque `Ord` boxes (only single non-`Ord` `<mo>` atoms are marked; multi-token groups like `{a+b}` keep existing grouping behavior).
- Modifying `\text{...}` multi-character literal text preservation (see `text-and-unit-space-fidelity`).

## Decisions

### 1. MathML IR: `<mo lspace="0em" rspace="0em">...</mo>` (single leaf token)

Use standard W3C MathML `<mo lspace="0em" rspace="0em">...</mo>` as the canonical IR and define a shared helper (e.g. `is_ordinary_mo(node: &MathNode) -> bool` and `make_ordinary_mo(node: &mut MathNode)`) checking that both `lspace` and `rspace` are present and parse to `0.0` (accepting `"0"`, `"0em"`, `"0pt"`, `"0px"`, `"0mu"` on import, always emitting `"0em"`).

- **Why over `<mrow><mo>,</mo></mrow>`:** A leaf token never gets unwrapped by `unwrap_mrow` / normalizers, requires exactly one horizontal caret step in `eqntide-editor` without redundant wrapper stops, and carries standard MathML semantics understood by external renderers.
- **Guard against redundant attributes:** Only apply `lspace="0em" rspace="0em"` when the single `<mo>` token's single visible character is `.` or has `symbols::class_of(ch) != Class::Ord` (i.e. `Punct`, `Bin`, `Rel`, `Open`, `Close`, or `Op` if ever braced). Already-`Ord` letters and digits (`a`, `1`) stay untouched.

### 2. LaTeX parsing: Standalone braced operator detection & argument-brace disambiguation

In `crates/eqntide/src/latex/extensions/`:
- Add native `\mathord` handling in `native.rs`: parse its argument via `math_argument()`; if it yields a single non-`Ord` `<mo>`, mark it ordinary (`lspace="0em" rspace="0em"`), otherwise return the parsed argument unchanged.
- Extend `try_braced_extension` in `mod.rs` to handle `{<inner>}` when **not** acting as an argument to a preceding script or unhandled argument-taking command:
  - Track whether the immediately preceding non-whitespace token emitted to `output` expects a braced argument (specifically `_`, `^`, or an explicit allowlist of unhandled argument-taking commands passed through to `latex2mathml` such as `\sqrt`, `\mathsf`, `\phantom`, `\color`, including after an optional `[...]` bracket argument like `\sqrt[3]{+}` — never zero-argument symbols such as `\alpha`, `\pi`, `\Delta`, `\sin`, `\leq`).
  - When `{...}` is standalone (not an argument), parse `<inner>` recursively; if it resolves to a single `<mo>` with a single non-`Ord` character and no stretchy fence attributes, mark it ordinary (`lspace="0em" rspace="0em"`) and emit a native marker. Otherwise backtrack (`self.pos = save`) so existing groups like `{a+b}` continue through `latex2mathml` unchanged.
- **Alternative considered:** Post-processing `latex2mathml` output to detect `<mrow><mo>,</mo></mrow>`. Rejected because `latex2mathml` flattens or inconsistently wraps `{,}` and cannot distinguish `x_{,}` from `{,}` reliably after the fact.

### 3. LaTeX serialization: Compact braces and `<mn>` decimal comma

- In `mathml_to_latex/tokens.rs` (`format_operator`): if `is_ordinary_mo(node)`, format the inner operator text via the existing operator/catalog mapping, **trim leading/trailing padding spaces** (so `map_operator("×")` `" \times "` becomes `\times`, not `{ \times }`), and emit `{<trimmed>}`.
- In `mathml_to_latex/mod.rs` (`"mn"` branch): if `node.text.trim()` contains `,`, replace `,` with `{,}` (so `<mn>3,14</mn>` from OMML emits `3{,}14`, while `<mn>3.14</mn>` remains `3.14`).
- In `mtef/decode/verify.rs`: ordinary `<mo lspace="0em" rspace="0em">,</mo>` already normalizes to `Token::Char(',', Style::Plain)`, matching both `TF_TEXT` and `TF_SYMBOL` bodies so verified `TeX Input Language` comments work seamlessly.

### 4. Box layout (`render/layout/row.rs`)

- In `Layout::row` (`"mo"` branch), pass `is_ordinary_mo(kid)` into `atoms_mo`:
  - When `ordinary` is `true`, set `class = Class::Ord`, `delim = None`, `fence_role = FenceRole::Neutral`, and `stretch = StretchPolicy::None`.
- In `Layout::class_of_node`, return `Class::Ord` when `node.tag == "mo" && is_ordinary_mo(node)`.
- Remove the legacy single-character `<mtext>` shortcut that delegated to `atoms_mo(..., ordinary = false)` so `1\text{,}21`, `2\text{:}3`, and `a\text{+}b` lay out as `Class::Ord` `Face::Text` atoms with zero operator padding and full caret stops.
- Note: `<mn>3,14</mn>` already renders via `text_styled` as a single `Class::Ord` box with zero comma spacing.

### 5. OMML encode/decode (`crates/eqntide/src/omml/`)

- **Encode (`omml/encode/mod.rs`)**: In `encode_node_inner`, when `node.tag == "mo" && is_ordinary_mo(node)`, build the standard `<m:r>` via `encode_run(node)` (which sets `<m:rPr><m:sty m:val="p"/></m:rPr>`, keeping math font and proper minus glyph `−`) and wrap it in `<m:box><m:e>...</m:e></m:box>`.
  - **Why `<m:box>` over `<m:nor/>` or merging runs:** `<m:box>` (ECMA-376 §22.1.2.13, default `opEmu=0`) is the standard OMML representation of a TeX `{...}` ordinary atom used by Word and Pandoc; it works uniformly for `3{,}14`, `a{,}b`, `2{:}3`, `a{+}b`, and `a{\times}b`, preserves math font glyphs, and never collides with `<mtext>` normal text.
- **Decode (`omml/decode.rs`)**: In the `"box"` arm, check `boxPr/opEmu`; if `opEmu` is not enabled (`!m_bool(box_pr, "opEmu")`) and the converted `<m:e>` unwraps to a single `<mo>` whose character has `class_of(ch) != Class::Ord` and is not a stretchy fence, set `lspace="0em"` and `rspace="0em"` on that `<mo>` and return it directly. Otherwise preserve existing unwrap behavior.

### 6. MTEF encode/decode (`crates/eqntide/src/mtef/`)

- **Encode (`mtef/encode/tokens.rs`)**:
  - In `encode_mo`, if `is_ordinary_mo(node)` and the single character is ASCII punctuation `,`, `.`, `;`, or `:`, emit `char_record(TF_TEXT, ch as u32)`. Real MathType suppresses automatic math spacing for `TF_TEXT` punctuation while rendering `,`, `.`, `;`, `:` cleanly in upright text style (matching digits). Likewise, in `encode_mn`, encode decimal `,` inside `<mn>` runs (such as `<mn>3,14</mn>` decoded from Word OMML) under `TF_TEXT` while keeping `.` under `TF_SYMBOL`.
  - For other ordinary operators (`+`, `−`, `=`, `×`, `≤`, `→`, etc.), keep normal math typeface encoding (`TF_SYMBOL` / `TF_MTEXTRA` / etc.) so MathType displays proper mathematical glyphs; EqnTide roundtrips preserve `{+}`, `{=}`, `{\times}` via the `TeX Input Language` comment (`mtef/comment.rs`).
- **Decode (`mtef/decode/templates/mod.rs`)**:
  - In `convert_objs(objs: &[MtefObj])`, before converting an `MtefObj::Char` with `is_textmode == true`, `embells.is_empty()`, and `mt_code` in `[',' as u16, '.' as u16, ';' as u16, ':' as u16]`, inspect the nearest preceding and nearest following non-`SizeMarker`/non-`Meta` records in `objs`.
  - If **neither** neighbor is a text-mode character (`MtefObj::Char { is_textmode: true, .. }`), decode the record as `<mo lspace="0em" rspace="0em">...</mo>` instead of `<mtext>`.
  - This guarantees that any isolated `TF_TEXT` comma (or semicolon/colon) in an MTEF stream — whether generated by EqnTide or authored directly in MathType via Text style (`Ctrl+Shift+E`), and whether or not a `TeX Input Language` comment is present (including equations containing Vietnamese text) — converts to `{,}` (or `{;}` / `{:}`) in LaTeX and `<m:box>` in OMML, while runs like `\text{a, b!}`, `\text{, }`, and `\text{(c.g.c)}` remain `<mtext>`.

### 7. Desktop Equation canvas typing & paste (`apps/desktop/src/app/keyboard/mod.rs` & `crates/eqntide-editor/`)

- **Auto-collapse on `}`**:
  - Only push `latex_groups` on `{` when `self.expects_latex_group` is `true` (so `{` inside `x^{3{,}14}` inserts a literal opening brace), and check `try_collapse_braced_ordinary_operator()` on `}` before `close_latex_group()`.
  - When `ch == '}'` is typed on the Equation canvas outside text runs, active command input, and active `latex_groups`, inspect the tokens immediately before the caret in the active row.
  - If the two preceding sibling nodes in the same row are:
    1. `<mo>{</mo>` (plain literal opening brace, not a stretchy fence), and
    2. a single-character `<mo>` whose character has `class_of(ch) != Class::Ord` and is not a stretchy fence or already ordinary,
  - then perform one undoable editor transaction replacing those two nodes with `<mo lspace="0em" rspace="0em">...</mo>` and placing the caret right after it (without inserting `}`).
  - Otherwise insert literal `}` as before, preserving `{y}`, `{1, 2}`, and `{x | x > 0}`.
  - Because the second node can be inserted either by direct typing (`{,}`, `{:}`, `{+}`) or by committing a `\command` (`{` then `\times` + `Enter` then `}`), both ASCII and command-based ordinary operators collapse seamlessly.
- **Canvas paste**:
  - Update the paste heuristic in `handle_canvas_keyboard` so text containing `{` and `}` (in addition to `\`) routes through `parse_latex_to_mathml` (with safe fallback to `insert_text` if the pasted text is not valid LaTeX, e.g. unmatched braces), enabling direct paste of `3{,}14`, `2{:}3`, and `a{+}b`.
- **Command popup**:
  - Register `\mathord` (or allow `\mathord{...}` parsing on `Enter` in the command popup; check `commands.rs` / catalog so `\mathord{,}` validates cleanly).

## Risks / Trade-offs

- **Risk: Unhandled LaTeX commands before `{+}` or `{,}` in `latex/extensions/mod.rs`** -> Mitigation: Maintain an explicit `expects_argument` state in `Scanner` covering `_`, `^`, and unhandled commands (including optional `[...]` arguments and multi-arg unhandled commands if any), and add targeted regression tests for `x_{+}`, `x_{,}`, `\sqrt{+}`, `\sqrt[3]{+}`, `\mathbf{+}`, `\text{,}`, and `x^{{+}}`.
- **Risk: Real Word / WPS rendering differences for `<m:box>` around `,` or `+`** -> Mitigation: Verify a generated `.docx` sample containing `3{,}14`, `a{,}b`, `2{:}3`, `a{+}b` in both Microsoft Word and WPS Writer during implementation/testing; `<m:box>` is standard ECMA-376 §22.1.2.13 and already used by Word's own UnicodeMath converter.
- **Risk: Accidental conversion of intentional single-character `\text{,}` in MTEF body-only decode** -> Mitigation: Only isolated `TF_TEXT` `,`, `;`, `:` with no adjacent text-mode character (including spaces) convert to `<mo lspace="0em" rspace="0em">`; `\text{, }`, `\text{a, b!}`, and ASCII equations carrying verified `TeX Input Language` comments (`3\text{,}14`) keep their exact source.
- **Risk: Canvas paste fallback when clipboard contains unmatched braces like `{a`** -> Mitigation: When a canvas paste triggers LaTeX parsing solely due to braces (without `\`), fall back to `insert_text` on parse error instead of rejecting plain text.
