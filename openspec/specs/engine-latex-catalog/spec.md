# engine-latex-catalog Specification

## Purpose

Defines LaTeX parsing, command standardization, ordinary math operators, geometry notation, and text/unit spacing fidelity across the core engine catalog.

## Requirements

### Requirement: Canonical explicit LaTeX serialization
When serializing a MathML equation to LaTeX (`to_latex`), the serializer SHALL emit standard, explicit LaTeX commands wherever a standard TeX, `amsmath`, or `amssymb` form exists rather than abbreviated aliases or custom non-standard macros.

#### Scenario: Relations, arrows, and set-minus serialize to explicit standard commands with clean spacing
- **WHEN** a MathML equation contains relational, arrow, or set-difference operators (`≤`, `≥`, `≠`, `→`, `←`, `⇒`, `⇔`, `∖`, or literal `\` set-minus)
- **THEN** `to_latex` emits `\leq`, `\geq`, `\neq`, `\rightarrow`, `\leftarrow`, `\Rightarrow`, `\Leftrightarrow`, and `\setminus` with consistent surrounding operator spacing (for example `A \setminus B` and `x \leq 0`)

#### Scenario: Standard spaces, style declarations, primes, and double bars serialize to standard TeX/LaTeX
- **WHEN** a MathML equation contains standard-width `<mspace>` elements, `mstyle` display/text style wrappers, prime marks up to triple prime (or legacy `⁗`), or nested double overbars/underbars
- **THEN** `to_latex` emits `\,`, `\:`, `\;`, `\!`, `\enspace`, `\quad`, `\qquad` (reserving `\hspace{...}` for non-standard widths), `{\displaystyle ...}` / `{\textstyle ...}`, `'`, `''`, `'''` (or `^{(4)}` for legacy `⁗`), and `\overline{\overline{...}}` / `\underline{\underline{...}}`

#### Scenario: Stacked fractions without bar serialize to standard LaTeX
- **WHEN** a MathML equation contains a fraction with zero line thickness (`linethickness="0"`) inside parentheses or bare
- **THEN** `to_latex` emits `\binom{n}{k}` when enclosed by parentheses and `{n \atop k}` when bare rather than `\atopfrac{n}{k}`

#### Scenario: Greek variants and named functions preserve distinctions and standard upright markup
- **WHEN** a MathML equation contains Greek variant identifiers (`ϵ`/`ε`, `ϕ`/`φ`, `θ`/`ϑ`, `π`/`ϖ`, `ρ`/`ϱ`, `σ`/`ς`), Latin-identical uppercase Greek glyphs, or upright named functions (`limsup`, `liminf`, `lg`, `sgn`, `lcm`, `arccot`)
- **THEN** `to_latex` distinguishes `\epsilon`/`\varepsilon`, `\phi`/`\varphi`, `\theta`/`\vartheta`, `\pi`/`\varpi`, `\rho`/`\varrho`, `\sigma`/`\varsigma`, avoids non-standard `\Alpha`–`\Chi` or `\omicron`, emits standard LaTeX function macros (`\limsup`, `\liminf`, `\lg`), and uses `\operatorname{...}` for non-builtin functions such as `\operatorname{sgn}`

### Requirement: Permissive LaTeX input acceptance for standard aliases and legacy extensions
When parsing LaTeX input from the LaTeX source box, Equation canvas command input, paste, or conversion APIs, the parser SHALL accept both short and explicit standard LaTeX aliases as well as legacy custom forms.

#### Scenario: Short, explicit, and legacy aliases parse to equivalent MathML
- **WHEN** the user enters `\le` or `\leq`, `\ge` or `\geq`, `\ne` or `\neq`, `\to` or `\rightarrow`, `\gets` or `\leftarrow`, `\implies` or `\Rightarrow`, `\iff` or `\Leftrightarrow`, `\land` or `\wedge`, `\lor` or `\vee`, `\lnot` or `\neg`, `\dots` or `\ldots`, `\smallsetminus`, `\varnothing`, `\lvert`/`\rvert`/`\lVert`/`\rVert`, `{\textstyle ...}` or `\textstyle{...}`, `\binom{n}{k}` or `{n \atop k}` or `\atopfrac{n}{k}`, or `\overline{\overline{x}}` or `\doubleoverline{x}`
- **THEN** the parser succeeds and produces equivalent MathML trees

### Requirement: Canonical internal normalization for set-minus and degree across MathML, OMML, and MTEF
When parsing LaTeX or decoding OMML/MTEF equations, equivalent representations of set-minus and degree SHALL converge to one canonical internal MathML, OMML, and MTEF/OLE representation and serialize back cleanly to standard explicit LaTeX.

#### Scenario: Degree inputs unify to one canonical representation and serialize as `^\circ`
- **WHEN** an equation enters via LaTeX as `90^\circ`, `90^{\circ}`, `90\degree`, or `90°`, or enters from OMML/MTEF encoding `°` (`U+00B0`)
- **THEN** all three produce the same canonical MathML, OMML, and MTEF/OLE output, and `to_latex` serializes the degree marker as `^\circ` while inline `\circ` (`∘`, `U+2218`) remains distinct

#### Scenario: Set-minus from LaTeX, OMML, or MTEF roundtrips as `\setminus`
- **WHEN** an equation containing set-minus enters via LaTeX (`\setminus`), OMML (`<m:t>∖</m:t>`), or MathType MTEF (`0x005C` / `0x2216`)
- **THEN** OMML/MTEF decode treats set-minus as an operator rather than an identifier or raw backslash escape, and `to_latex` serializes it as `\setminus`

### Requirement: Retention of MathML/OMML-only and custom extension commands
Commands representing MathML, OMML, or MathType constructs without a standard LaTeX equivalent SHALL remain parseable, serializable, and selectable in the desktop command catalog.

#### Scenario: MathML/OMML-only constructs survive LaTeX roundtrip
- **WHEN** an equation uses `\enclose{longdiv}{...}`, `\enclose{roundedbox}{...}`, `\enclose{top left}{...}`, `\tsfrac{...}{...}`, `\sfrac{...}{...}`, `\prescript{...}{...}{...}`, `\overaccent{...}{...}`, `\underaccent{...}{...}`, directional harpoon/under-accents, or MathType-specific symbols without standard LaTeX equivalents
- **THEN** parsing and `to_latex` roundtrip preserve the structural semantics and attributes without error

### Requirement: Standard-aligned desktop command suggestions and palette templates
The desktop LaTeX command popup and palette templates SHALL surface standard explicit LaTeX forms while keeping MathML/OMML-only extensions accessible. `\operatorname` and `\hspace` SHALL use empty slots, `\textstyle`/`\displaystyle` SHALL expand to scoped TeX declarations safely across editors, the full-box tile SHALL emit `\boxed{#?}`, and non-builtin function and double-bar popup entries SHALL use standard `\operatorname{...}` and nested `\overline`/`\underline` keys.

#### Scenario: Command popup and palette prefer standard explicit LaTeX
- **WHEN** the user opens command suggestions or inserts a palette template for primes, double bars, standard spaces, binomials, full boxes, named operators, horizontal spaces, or style declarations
- **THEN** the command catalog provides standard forms (`\,`, `\quad`, `\binom{#?}{#?}`, `\overline{\overline{#?}}`, `\underline{\underline{#?}}`, `\boxed{#?}`, `\operatorname{#?}`, `\operatorname{sech}`–`\operatorname{lcm}`, `\hspace{#?}`, `{\textstyle #?}`, `{\displaystyle #?}`) and omits quadruple-prime (`\qprime`, `{#?}^{⁗}`) and non-standard command keys (`\doubleoverline`, `\doubleunderline`, `\sech`, `\sgn`, `\lcm`, `\tg`, etc.) rather than emitting custom replacements (`\hspace{0.166667em}`, `\atopfrac`, `\doubleoverline`, `\enclose{box}{#?}`) or hardcoded defaults (`\operatorname{sgn}`, `\hspace{1em}`)

#### Scenario: Style declaration completion stays valid across both LaTeX source and Equation Canvas
- **WHEN** the user accepts `\textstyle` or `\displaystyle` from command completion in `LaTeX source` or in the Equation Canvas inline command buffer
- **THEN** `LaTeX source` inserts `{\textstyle }` or `{\displaystyle }` with the caret inside the scoped group, and the Equation Canvas accepts the completed style expression without producing an escaped `\{\textstyle }` syntax error

#### Scenario: Canonical roundtrip across MathML, OMML, MTEF, and CLI remains unchanged
- **WHEN** the user enters standard aliases such as `\le`/`\leq`, `\implies`/`\Rightarrow`, `\to`/`\rightarrow`, or `\bar`/`\overline` in the Equation editor or CLI
- **THEN** both forms continue normalizing to the same canonical MathML, OMML, and MTEF representations and reverse serialization continues emitting the single canonical explicit LaTeX command

### Requirement: Complete named mathematical function parity across LaTeX, MathML, OMML, and MTEF
All named mathematical functions surfaced in the desktop `Functions` catalog (trigonometric, inverse trigonometric, hyperbolic, inverse hyperbolic, regional trigonometric aliases, logarithmic/exponential, limit/extremum, and algebraic operators) SHALL parse cleanly from LaTeX, render as upright mathematical function operators, serialize to canonical explicit LaTeX, and preserve upright function semantics across MathML, OMML, and MTEF/OLE conversions.

#### Scenario: Standard and operatorname functions parse, render upright, and serialize canonically
- **WHEN** an equation uses any supported named function—including standard LaTeX macros (`\sin`, `\cos`, `\tan`, `\cot`, `\sec`, `\csc`, `\arcsin`, `\arccos`, `\arctan`, `\sinh`, `\cosh`, `\tanh`, `\coth`, `\log`, `\ln`, `\lg`, `\exp`, `\lim`, `\limsup`, `\liminf`, `\min`, `\max`, `\sup`, `\inf`, `\det`, `\dim`, `\ker`, `\deg`, `\arg`, `\gcd`, `\Pr`) or `\operatorname{...}` functions (`arccot`, `arcsec`, `arccsc`, `sech`, `csch`, `arsinh`, `arcosh`, `artanh`, `arcoth`, `tg`, `ctg`, `cotg`, `cosec`, `hom`, `lcm`, `sgn`, `mod`)
- **THEN** LaTeX parsing produces upright function MathML without parse errors, `to_latex` serializes standard macros directly and non-builtin names via `\operatorname{...}`, and OMML and MTEF/OLE roundtrips retain upright function formatting

#### Scenario: Spaced and unspaced limit superior/inferior unify across renderer and encoders
- **WHEN** `\limsup` or `\liminf` is parsed to MathML or imported with `"lim sup"` / `"lim inf"` / `"limsup"` / `"liminf"` text
- **THEN** layout rendering, OMML encoding, MTEF encoding, and `to_latex` all treat both spaced and unspaced forms consistently as upright limit operators

### Requirement: Full native `\text{...}` parsing and space-preserving serialization
When parsing LaTeX input containing `\text{...}`, the parser SHALL preserve all spaces (leading, interior, trailing, and space-only), digits, punctuation, Unicode/Vietnamese characters, and standard LaTeX text escapes into `<mtext>`, and `to_latex` SHALL serialize `<mtext>` without stripping boundary spaces or collapsing space-only runs.

#### Scenario: Text with spaces, digits, punctuation, and Vietnamese parses to `<mtext>` and converts to MathType
- **WHEN** LaTeX input contains `\text{hello world}`, `\text{5 cm}`, `\text{m/s}`, `\text{với }x\text{ (khi }x > 0\text{)}`, or `\text{ }`
- **THEN** parsing succeeds without truncation or parse error, produces `<mtext>` with exact text and whitespace intact, and converts cleanly to MathType OLE/MTEF, OMML, and EMF/PNG previews

#### Scenario: Escaped LaTeX text punctuation roundtrips cleanly
- **WHEN** LaTeX input contains `\text{a\_b \& \{c\} \% \$ \# \textbackslash{}}`
- **THEN** parsing unescapes those sequences into literal text inside `<mtext>` and `to_latex` serializes them back as valid `\text{...}` without losing boundary spaces

### Requirement: Continuous LaTeX serialization of adjacent text
The serializer SHALL combine consecutive MathML text siblings into one `\text{...}` span, preserve their spaces, and normalize nonbreaking spaces to ordinary spaces in LaTeX output.

#### Scenario: MathType text characters recombine after a roundtrip
- **WHEN** `\text{ khi}x\text{ với }` is converted to MathType and back to LaTeX
- **THEN** the output is `\text{ khi}x\text{ với }` with one text argument on each side of the math variable `x`

### Requirement: Confirmation of braced text commands on the desktop canvas
The desktop command catalog SHALL offer `\text` and all supported non-structural braced commands (`\mathbb`, `\mathfrak`, `\mathcal`, `\mathscr`, `\mathrm`, `\mathbf`, `\mathit`, `\boldsymbol`, `\operatorname`, `\hspace`, `\textstyle`, `\displaystyle`, `\enclose`). The canvas SHALL insert from these commands only when the user presses `Enter` with complete, non-empty, and valid braced arguments.

#### Scenario: A complete argument remains buffered until Enter
- **WHEN** the user types `\text{5 cm }` or `\mathbb{R}` on the desktop canvas
- **THEN** the command remains editable in the buffer after `}`, and `Enter` inserts the parsed MathML node and places the caret after it in Math mode

#### Scenario: An incomplete text command is invalid
- **WHEN** the user presses `Enter` after `\text` or with an unfinished or empty text argument (`\text{}`)
- **THEN** the canvas reports an invalid LaTeX command in the bottom status bar and retains the buffer for correction while leaving the equation unchanged

#### Scenario: An incomplete or empty braced font, style, spacing, operator, or enclosure command is invalid
- **WHEN** the user presses `Enter` after bare `\mathbb`, `\mathfrak`, `\mathcal`, `\mathscr`, `\mathrm`, `\mathbf`, `\mathit`, `\boldsymbol`, `\operatorname`, `\hspace`, `\textstyle`, `\displaystyle`, `\enclose`, with an unfinished argument, or with empty braces (`{}`)
- **THEN** the canvas reports an invalid LaTeX command in the bottom status bar and retains the buffer for correction while leaving the equation unchanged

### Requirement: Text and Math caret stops on the desktop canvas
The canvas SHALL distinguish the Text insertion point just inside each edge of a text span from the Math insertion point just outside it. The caret SHALL use the selected canvas palette's color for the active mode. Text mode SHALL accept literal input, and typed Space SHALL insert a character only in Text mode.

#### Scenario: Arrows switch modes at either edge
- **WHEN** the user arrows outward from a Text endpoint or inward from its adjacent Math insertion point
- **THEN** the caret switches mode at the same visual position and immediately uses the new mode color. Arrows within Text move across a visible character, including a decomposed Vietnamese letter

#### Scenario: Text mode accepts spaces and literal shortcut characters
- **WHEN** the user types Space or a backslash inside a text span
- **THEN** the character is inserted as text and no LaTeX command popup opens. Space at an adjacent Math insertion point leaves the equation unchanged

#### Scenario: Enter exits an existing text span
- **WHEN** the user presses Enter while editing an existing text span on the canvas
- **THEN** the caret moves after the span in Math mode

#### Scenario: The caret color uses the active canvas preset
- **WHEN** the canvas uses a light or dark preset selected in Settings and the caret switches modes
- **THEN** the caret is blue in Math and amber in Text using the active preset colors, with no text-span underline

### Requirement: Alphabet and syntax validation for specialized math-font commands in desktop authoring
When authoring LaTeX on the desktop application, specialized mathematical alphabet commands (`\mathbb`, `\mathcal`, `\mathscr`, `\mathfrak`) SHALL validate that their braced argument contains only characters supported by both the desktop renderer and MathType/OMML exports without nested script or structural markup.

#### Scenario: Supported alphabet characters pass validation
- **WHEN** desktop validation inspects `\mathbb{R}`, `\mathbb{Z}`, `\mathbb{k}`, `\mathcal{A}`, `\mathcal{L}`, `\mathscr{A}`, or `\mathfrak{Ag}`
- **THEN** validation succeeds (`\mathbb` allows uppercase `A–Z` and lowercase `k`; `\mathcal` allows uppercase `A–Z` and lowercase `l`; `\mathscr` allows `A–Z` and `a–z`; `\mathfrak` allows `A–Z` and `a–z`)

#### Scenario: Unsupported digits, operators, or nested scripts fail desktop validation
- **WHEN** desktop validation inspects `\mathbb{1^2}`, `\mathbb{1}`, `\mathbb{a}`, `\mathcal{1}`, `\mathfrak{1}`, or `\mathbb{R^2}`
- **THEN** validation fails with a specific diagnostic message and blocks committing or saving from the desktop editor, while batch/document conversion APIs retain permissive parsing for legacy external documents

### Requirement: Grouped serialization of styled MathML expressions
When converting MathML with `mathvariant` attributes back to LaTeX, uniform styled subtrees and consecutive styled sibling nodes SHALL be emitted inside a single enclosing style command rather than wrapping each token separately, and `script` runs containing lowercase letters other than `l` SHALL emit `\mathscr`.

#### Scenario: Compound styled expression serializes without per-token repetition
- **WHEN** `mathml_to_latex` serializes parsed MathML for `\mathbf{x^2 + 2x - 1 = 0}`, `\boldsymbol{x^2 + 2x - 1 = 0}`, `\mathrm{H_2O + m/s^2}`, `\mathit{x^2 + 2x}`, `\mathbb{RZ}`, `\mathfrak{Ag}`, `\mathcal{AL}`, or `\mathscr{Aa}`
- **THEN** each expression is emitted with a single outer style command (`\mathbf{x^{2}+2x-1=0}`, `\boldsymbol{x^{2}+2x-1=0}`, `\mathrm{H_{2}O+m/s^{2}}`, `\mathit{x^{2}+2x}`, `\mathbb{RZ}`, `\mathfrak{Ag}`, `\mathcal{AL}`, `\mathscr{Aa}`) that roundtrips cleanly through desktop LaTeX validation

### Requirement: Canonical over-accent serialization and permissive accent alias input
When serializing MathML over-accents for `^`, `~`, `→`, and `⏜`, `to_latex` SHALL emit `\widehat{...}`, `\widetilde{...}`, `\overrightarrow{...}`, and `\wideparen{...}` respectively, while LaTeX parsing SHALL continue accepting `\hat`, `\tilde`, `\vec`, `\overparen`, and `\overgroup` into the same internal MathML, OMML, and MTEF representations.

#### Scenario: Over-accents serialize to wide and explicit canonical commands
- **WHEN** `to_latex` serializes parsed MathML for over-hat, over-tilde, over-right-arrow, or over-arc accents
- **THEN** it emits `\widehat{...}`, `\widetilde{...}`, `\overrightarrow{...}`, and `\wideparen{...}`

#### Scenario: Short accent aliases parse equivalently and normalize on re-export
- **WHEN** the user enters `\hat{x}`, `\tilde{x}`, `\vec{x}`, or `\overparen{x}`
- **THEN** the parser produces the same MathML AST and visual canvas output as `\widehat{x}`, `\widetilde{x}`, `\overrightarrow{x}`, and `\wideparen{x}`, and re-serializing emits `\widehat{x}`, `\widetilde{x}`, `\overrightarrow{x}`, and `\wideparen{x}`

### Requirement: Extensible arrow alias input normalization
LaTeX parsing SHALL accept `\xrightarrow[below]{above}` and `\xleftarrow[below]{above}` (with optional `[below]` and empty `{above}` combinations) into the same `<mover>`, `<munder>`, and `<munderover>` representations as `\overset` and `\underset` labeled arrows, while `to_latex` continues serializing them canonically as `\overset`/`\underset`.

#### Scenario: Extensible right and left arrows map to canonical overset/underset forms
- **WHEN** `\xrightarrow{a}`, `\xrightarrow[b]{}`, `\xrightarrow[b]{a}`, or the `\xleftarrow` equivalents are parsed
- **THEN** the parser emits the same MathML AST as `\overset{a}{\rightarrow}`, `\underset{b}{\rightarrow}`, and `\overset{a}{\underset{b}{\rightarrow}}` (and `\leftarrow` counterparts) and re-serializes to the canonical `\overset`/`\underset` forms

### Requirement: Delimited double-bar matrix serialization
When parsing `\begin{Vmatrix}...\end{Vmatrix}`, the parser SHALL attach prefix and postfix attributes to its stretchy `‖` delimiters so `to_latex` emits `\left\Vert \begin{matrix}...\end{matrix} \right\Vert` and preserves stretchy fence semantics across LaTeX roundtrips.

#### Scenario: Double-bar matrix roundtrips with stretchy fences
- **WHEN** `\begin{Vmatrix} a & b \\ c & d \end{Vmatrix}` is parsed to MathML and serialized via `to_latex`
- **THEN** `to_latex` emits `\left\Vert \begin{matrix} a & b \\ c & d \end{matrix} \right\Vert` and re-parsing preserves `stretchy="true"` on both `‖` fence operators

### Requirement: Left-aligned `aligned` serialization for systems and cases
When parsing `\begin{cases}...\end{cases}` or `\begin{aligned}...\end{aligned}`, the parser SHALL produce an `<mtable>` with `columnalign="left"` (wrapped in `{` and empty right delimiters for `cases`). `to_latex` SHALL serialize all-left-aligned `<mtable>` elements as `\begin{aligned}...\end{aligned}` while preserving `\begin{array}{...}` for non-all-left tables and keeping left alignment across OMML, MTEF, and rendering.

#### Scenario: Multi-column cases serializes as aligned
- **WHEN** `\begin{cases} a & b \\ c & d \end{cases}` is parsed to MathML and serialized via `to_latex`
- **THEN** the `<mtable>` has `columnalign="left"` and `to_latex` emits `\left\{ \begin{aligned} a & b \\ c & d \end{aligned}\right.`

#### Scenario: Single-column systems serialize as aligned
- **WHEN** `\left\{ \begin{array}{l} x \\ y \end{array} \right.` or `\left[ \begin{aligned} x = 1 \\ y = 2 \end{aligned}\right.` is parsed to MathML and serialized via `to_latex`
- **THEN** `to_latex` emits `\left\{ \begin{aligned} x \\ y \end{aligned}\right.` and `\left[ \begin{aligned} x=1 \\ y=2 \end{aligned}\right.` respectively

#### Scenario: Mixed-alignment arrays remain array environments
- **WHEN** `\begin{array}{lcr} a & b & c \end{array}` is parsed to MathML and serialized via `to_latex`
- **THEN** `to_latex` continues emitting `\begin{array}{lcr} a & b & c \end{array}`

### Requirement: Left and right scripts share one base
EqnTide SHALL represent complementary left and right scripts on a common base as one MathML `mmultiscripts` element. Each script SHALL retain its source range and position through editing, rendering and conversion to and from OMML and MathType.

#### Scenario: Right scripts inside or after a prescript
- **WHEN** the input is `\prescript{a}{b}{X}_{i}^{j}` or `\prescript{a}{b}{X_{i}^{j}}`
- **THEN** the slots are `X`, `i`, `j`, `mprescripts`, `b`, `a` in MathML order and the canonical LaTeX is `\prescript{a}{b}{X}_{i}^{j}`
- **AND** an absent member of a script pair uses `none` and produces no visible placeholder or empty right script in LaTeX

#### Scenario: A second exponent applies to the entire expression
- **WHEN** the input is `{\prescript{a}{b}{X}^{c}}^{d}`
- **THEN** the outer exponent `d` retains its own superscript and the inner exponent `c` stays attached to `X`

### Requirement: Derivative marks follow their base
EqnTide SHALL normalize a pure right-hand derivative of order one through three to a baseline operator using the glyph `′`, `″` or `‴` at the base's size. OMML SHALL use a direct math run. MTEF SHALL use a native prime embellishment for a single character or a direct mark for a compound base. Neither format SHALL allocate a superscript slot for the derivative.

#### Scenario: Derivatives with and without other scripts
- **WHEN** the author enters `f'`, `f''`, `f'''`, `f^{\prime}`, `f_i'`, `f'_i`, `(fg)'` or `\prescript{a}{b}{f}''`
- **THEN** the mark follows the base in the editor, rendered output, OMML and MathType, preserving any left scripts and lower index
- **AND** `f_{i'}` keeps the mark on the index, while powers, mixed exponents, angular minutes and seconds retain their own roles

#### Scenario: Equivalent derivative spellings use the same MathType records
- **WHEN** a variable is followed by one to three apostrophes, the same number of `\prime` commands, or a superscript containing only those commands
- **THEN** MathType receives `EMB_1PRIME`, `EMB_2PRIME` or `EMB_3PRIME` on that variable according to the order
- **AND** canonical LaTeX uses `f'`, `f''` or `f'''` for the corresponding derivative of `f`, including after decoding MTEF

#### Scenario: Saving a MathType equation without editing it
- **WHEN** a MathType equation contains one to three consecutive keyboard apostrophes after a variable, or an equivalent native prime embellishment
- **THEN** the first save in EqnTide produces the same derivative glyph and spacing in the EMF preview as direct LaTeX input and reopening the saved OLE
- **AND** apostrophes in normal text remain literal

### Requirement: Prime preservation inside prescript arguments
When serializing `<mmultiscripts>` prescript children that contain `′` (`U+2032`), `to_latex` SHALL emit `\prime` rather than `'`, while continuing to emit `'`, `''`, and `'''` for right-hand prime scripts.

#### Scenario: Left prime preserves `\prime` through roundtrip
- **WHEN** `\prescript{\prime}{}{x}` is parsed and serialized via `to_latex`
- **THEN** `to_latex` emits `\prescript{\prime}{}{x}` and re-parsing preserves `<mo>′</mo>` inside the prescript slot while `f'` continues serializing as `f'`

### Requirement: Cross-backend metadata parity for big operators, limit functions, and LaTeX aliases
Every supported big operator (including `∱`, `⨃`, `⨄`, `⨅`, and `⨆`), limit function (including `limsup` and `liminf`), and LaTeX alias SHALL resolve from one canonical metadata inventory across LaTeX parsing, MathML-to-LaTeX serialization, OMML conversion, MTEF conversion, and desktop authoring validation.

#### Scenario: Extended big operators convert consistently across LaTeX, OMML, MTEF, and editor navigation
- **WHEN** an equation contains `\bigsqcup_{i=1}^{n} A_i`, `\biguplus_{i=1}^{n} A_i`, or a clockwise integral `∱` with bounds
- **THEN** LaTeX parsing, OMML encoding, MTEF encoding, MathML-to-LaTeX serialization, and editor operand/limit navigation all classify the operator consistently as a big operator without backend-specific omissions

#### Scenario: Limit superior and limit inferior behave consistently in MathML-to-LaTeX large-operator checks
- **WHEN** an equation containing `\limsup_{n \to \infty} a_n` or `\liminf_{n \to \infty} a_n` is converted to MathML and serialized back to LaTeX
- **THEN** `to_latex` preserves limit-operator placement and serializes `\limsup` and `\liminf` consistently with `\lim`, `\min`, and `\max`

#### Scenario: Desktop authoring validation matches engine delimiter, command-arity, and alphabet metadata
- **WHEN** desktop validation evaluates braced specialized-alphabet commands, required command arguments, or `\left`/`\right` fence delimiters
- **THEN** validation accepts and rejects the exact same delimiter set, command arities, and alphabet characters defined by the engine metadata without drifting from LaTeX parsing

### Requirement: LaTeX provenance classification for shared math commands
The shared equation command catalog SHALL classify each math command by its real LaTeX provenance (`Core`, `Ams`, `CtanPackage`, or `CompatMacro`) and TikZ argument-frame arity so downstream editors can share one authoritative math inventory while distinguishing native TeX/LaTeX commands from package-dependent and MathType/OMML compatibility commands.

#### Scenario: Standard, package, and compatibility commands expose accurate provenance
- **WHEN** a consumer queries the shared math catalog for `\frac`, `\leqslant`, `\cancel`, and `\enclose`
- **THEN** `\frac` is classified as `Core` with two braced arguments, `\leqslant` as `Ams`, `\cancel` as `CtanPackage("cancel")` with one braced argument, and `\enclose` as `CompatMacro` with two braced arguments

### Requirement: Deterministic package command meanings in equations
Equation input SHALL use the same package conventions across authoring and conversion regardless of the local TeX installation or active TikZ template. Existing core commands SHALL keep their meaning. Supported aliases SHALL map to equivalent mathematical structures.

#### Scenario: Conflicting names
- **WHEN** the input is `a\div b`, `\divergence\vb{E}`, `\qty{5}{\metre}` or `\quantity(x+y)`
- **THEN** the results are division, divergence, a physical quantity and a parenthesized sum respectively
- **AND** `\qty(x+y)` produces a diagnostic directing the author to `\quantity(x+y)`

#### Scenario: Distinct Dirac argument conventions
- **WHEN** a formula contains `\braket{a}{b}`, `\braket{a|b}` or `\Braket{a|A|b}`
- **THEN** the two-group physics form and the single-group braket forms consume exactly their arguments and preserve every separator and subsequent term

### Requirement: Portable LaTeX from physics structures
Without verified source, serialization SHALL emit explicit, reparseable expressions using standard LaTeX and AMS forms where available. It SHALL preserve necessary existing extensions and SHALL avoid guessing original package macros from ordinary math.

#### Scenario: Canonical units and derivatives
- **WHEN** OMML contains the equivalents of `\qty{9.81}{m/s^2}` and `\dv{x}{t}`
- **THEN** generated LaTeX is equivalent to `9.81\,\mathrm{m/s^{2}}` and `\frac{\mathrm{d}x}{\mathrm{d}t}` respectively
- **AND** subsequent parsing and serialization preserve the same structures and spacing without additional wrappers

#### Scenario: Existing equations remain stable
- **WHEN** input includes `\vec{x}`, `\mathrm{kg/m}`, `3{,}14`, `\text{ với }`, `\sin x` or an ordinary product `mV`
- **THEN** existing normalization and text boundaries remain intact without inferring a physical quantity

### Requirement: Canonical aliases in verified equation source
The editor, bridge and conversion service SHALL use primary command forms for existing and new equation aliases on commit and LaTeX export. MTEF writers SHALL store normalized source when representable. Readers SHALL normalize verified legacy source. Distinct commands, explicit groups and literal text SHALL survive normalization.

#### Scenario: Mixed equation with nested aliases
- **WHEN** the user commits `\dv{\vb{v}}{t}\le\SI{5}{\metre}`
- **THEN** the exported LaTeX and stored MTEF source are `\dv{\mathbf{v}}{t}\leq\qty{5}{\metre}`
- **AND** exporting the result again produces the same source

#### Scenario: Reopening a legacy equation
- **WHEN** a MathType or editable EMF equation contains a legacy MTEF source record with `\vb{F}`
- **THEN** the reader returns `\mathbf{F}` if the original and normalized source both match the body
- **AND** a stale record is discarded and the equation body determines the output

### Requirement: Unsupported package syntax is explicit
Malformed or unsupported forms of recognized physics commands SHALL report an actionable error. Conversion SHALL preserve the affected original when the requested output cannot faithfully represent it.

#### Scenario: Unsupported or incomplete input
- **WHEN** conversion encounters `\qty{5}`, `\unit{\unknownunit}`, `\qty[unknown-key=true]{5}{m}`, malformed reaction syntax or an excessive nesting depth
- **THEN** the diagnostic identifies the offending command, option or limit, with no silently dropped content or misleading successful conversion
- **AND** batch processing retains the affected original and follows the existing failure reporting policy

### Requirement: Shared package command metadata
The core catalog SHALL supply the parser and both completion surfaces with package identities, supported signatures and unit vocabulary. Package-specific overloads SHALL remain distinguishable.

#### Scenario: One catalog and one equation pipeline
- **WHEN** a user enters an expression combining `\frac`, `\SI` and `\dv`
- **THEN** completions come from the existing command inventory and native parsing produces ordinary editable nodes in a single tree
- **AND** source handling, serialization and format conversion use the existing equation pipeline without selecting a subject or a separate catalog

#### Scenario: Package provenance
- **WHEN** clients query qty, dv or braket
- **THEN** the catalog identifies siunitx, physics and the applicable braket signatures without requiring desktop-specific command definitions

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

### Requirement: Render-only notation projection keeping OMML, MTEF, and LaTeX canonical
The engine SHALL support first-class `\backsim` (`∽`, `U+223D`) and a render-only `SymbolNotation` mode (`Textbook` default, `Ams` opt-in). Under `Textbook` mode, visual renderers SHALL draw relational `\backsim` with the curled lazy-S glyph and project relational `\parallel` to `⫽` (`U+2AFD`), leaving `\sim` (`U+223C`) unchanged while keeping LaTeX, OMML, and MTEF canonical. Under `Ams` mode, all outputs SHALL use standard AMS / LaTeX glyphs.

#### Scenario: Vietnamese mode renders Vietnamese glyphs in previews while keeping OMML and MTEF canonical
- **WHEN** an equation `\triangle ABC \backsim \triangle A'B'C'`, `AB \parallel CD`, or `x \sim y` is rendered or exported under `Textbook` notation (default, legacy alias `vietnamese`)
- **THEN** the LaTeX source remains `\triangle ABC \backsim \triangle A'B'C'`, `AB \parallel CD`, and `x \sim y`
- **AND** OMML output (`omml`, `flat_opc_omml`, `pptx_omml`, `To OMML` DOCX) contains canonical `Cambria Math` `∽` (`U+223D`), `∥` (`U+2225`), and `∼` (`U+223C`) rather than `⫽`
- **AND** MathType MTEF payloads (`mathtype`, `flat_opc_mathtype`, `picture`, `To Modern MathType` DOCX, and MTEF embedded inside EMF `EMR_COMMENT`) encode canonical `U+223D` for `\backsim`, `U+2225` (`TF_MTEXTRA`) for `\parallel`, and `U+223C` (`TF_SYMBOL`) for `\sim`
- **AND** Canvas, Pinned previews, Palette icons, EMF, PNG, and SVG (including MathType OLE previews and Toggle TeX) render `\backsim` with the curled lazy-S glyph and `\parallel` as `⫽`, while `\sim` renders identically to `Ams` mode

#### Scenario: International mode preserves standard LaTeX glyphs everywhere
- **WHEN** an equation containing `\sim`, `\backsim`, or `\parallel` is rendered or exported under `Ams` notation (legacy alias `international`)
- **THEN** Canvas, Pinned previews, Palette icons, EMF, PNG, SVG, OMML, and MathType MTEF use standard `∼` (`U+223C`), STIX Two Math's native reversed tilde `∽` (`U+223D`), and `∥` (`U+2225`)

### Requirement: Accent and norm-fence exclusions for notation projection
`Textbook` notation projection SHALL NOT transform `\sim` (`U+223C`) or tilde accents (`\widetilde`, `\undertilde`, `\tilde`), SHALL project relational `\backsim` (`<mo>∽</mo>`) consistently even inside over/under labels and limits (`\underbrace`, `\xrightarrow`, `\overset`, `\sum`), and SHALL NOT transform double-bar fence delimiters (`\left\Vert ... \right\Vert`, `<mo stretchy="true">∥</mo>`, or matched norm fences).

#### Scenario: Wide tilde accent is unaffected by Vietnamese mode
- **WHEN** `\widetilde{AB} \backsim \widetilde{CD}`, `\underbrace{x}_{a \backsim b}`, `\xrightarrow{a \backsim b}`, or `x \sim y` is rendered under `Textbook` notation
- **THEN** the over-tilde accents on `AB` and `CD` and relational `\sim` remain unchanged
- **AND** relational `\backsim` receives curled lazy-S rendering in both top-level expressions and over/under labels or limits

#### Scenario: Norm delimiters are unaffected by Vietnamese mode
- **WHEN** `\left\Vert x \right\Vert` or `\begin{Vmatrix} a & b \end{Vmatrix}` is rendered under `Textbook` notation
- **THEN** the vertical double-bar fences remain vertical norm delimiters rather than `U+2AFD`

### Requirement: Curled lazy-S rendering for U+223D in EqnTide renderers
When rendering relational `\backsim` (`∽`, `U+223D`) through EqnTide's bundled STIX Two Math font backend, the renderer SHALL draw the vertically flipped outline of `∾` (`U+223E`) with matching advance width and ink bounds under `Textbook` notation, and SHALL draw `STIXTwoMath-Regular.ttf`'s native `U+223D` reversed tilde glyph under `Ams` notation.

#### Scenario: Canvas, EMF, PNG, and SVG render U+223D as vertically flipped U+223E
- **WHEN** an expression containing `\backsim` (`U+223D`) is laid out and rendered to alpha masks, PNG, EMF, or SVG
- **THEN** under `Textbook` notation its outline segments and raster coverage match the vertically flipped `U+223E` outline from `STIXTwoMath-Regular.ttf`
- **AND** under `Ams` notation its outline segments and raster coverage match the native `U+223D` outline from `STIXTwoMath-Regular.ttf`
- **AND** advance width, ink bounds, and interactive hit regions remain consistent with the drawn glyph in both modes

### Requirement: Canonical MTEF 5.0 encoding without custom font definitions
MTEF 5.0 SHALL encode `\sim` (`0x223C`) via `TF_SYMBOL` with no custom font definitions, `\backsim` (`0x223D`) via `WinAllCodePages` + 5-byte `CHAR` (`Yu Gothic` Bold in `Textbook`, `Malgun Gothic` Plain in `Ams`), and relational `\parallel` (`0x2225`) via `MS Gothic` Plain in `Textbook` or `TF_MTEXTRA` (no custom font defs) in `Ams`.

#### Scenario: MathType MTEF stays canonical while EMF preview reflects Vietnamese notation
- **WHEN** `\triangle ABC \backsim \triangle DEF`, `AB \parallel CD`, and `x \sim y` are packaged to MathType OLE, FlatOPC MathType, or `picture` under `Textbook` or `Ams` notation
- **THEN** equations containing only `\sim` (and `\parallel` under `Ams`) contain no custom `Yu Gothic`, `MS Gothic`, `Malgun Gothic`, or `Cambria Math` font definition and encode `0x223C` (`TF_SYMBOL`) and `0x2225` (`TF_MTEXTRA`)
- **AND** equations containing `\backsim` emit `"WinAllCodePages"` `ENCODING_DEF` + a 5-byte `CHAR` (`opts = 0x00`, `MTCode = 0x223D`) using `"Yu Gothic"` (Bold) under `Textbook` and `"Malgun Gothic"` (Plain) under `Ams`
- **AND** equations containing relational `\parallel` under `Textbook` emit `"WinAllCodePages"` + `"MS Gothic"` (Plain) with canonical `MTCode = 0x2225` (while explicit double-bar fences stay `TF_MTEXTRA`)
- **AND** decoding embedded MTEF—including MathType-authored equations using Plain styles such as `Malgun Gothic` Plain or `MS Gothic` Plain—recovers canonical `<mo>∽</mo>` -> `\backsim`, `<mo>∼</mo>` -> `\sim`, and `<mo>∥</mo>` -> `\parallel` and renders according to the active `SymbolNotation` setting
- **AND** the rendered EMF preview bytes for `\backsim` and `\parallel` differ between `Textbook` and `Ams` modes while `\sim` EMF bytes remain identical

### Requirement: TeX relational spacing, OMML tokenization, and lossless LaTeX round-trip decoding
The pipeline SHALL register `\backsim` (`∽`, `U+223D`) in the canonical command catalog (`Relations`) and keep `∽` (`U+223D`) and `⫽` (`U+2AFD`) in `RELATIONS` as `Class::Rel`, preserving TeX spacing identical to `∼` and `∥`, OMML `<mo>` tokenization via `relations::contains`, and lossless LaTeX round-trip decoding (`∼` -> `\sim`, `∽` -> `\backsim`, `⫽` -> `\parallel`).

#### Scenario: Legacy OMML equations containing Vietnamese symbols decode back to standard LaTeX
- **WHEN** an OMML equation containing `∼` (`U+223C`), `∽` (`U+223D`), or `⫽` (`U+2AFD`) is converted back to LaTeX (such as via Toggle TeX or double-click editing)
- **THEN** `A∼B`, `A∽B`, and `AB⫽CD` tokenize each relation as `<mo>` via `relations::contains`, without redundant `OMML_OPERATOR_ALIASES` entries
- **AND** `∼` decodes to `\sim`, `∽` decodes to `\backsim`, and `⫽` decodes to `\parallel` regardless of the currently active `SymbolNotation` setting

#### Scenario: Vietnamese geometry symbols match international relational spacing
- **WHEN** `a \backsim b`, `a \sim b`, and `a \parallel b` are laid out under `Textbook` or `Ams` notation
- **THEN** `∽` and `⫽` belong to `RELATIONS`, are not binary operators, and both `class_of` and layout node classification return `Class::Rel`
- **AND** each side receives `5/18 em` TeX thick spacing in Display and Text contexts, identical to `∼` and `∥`
- **AND** each side receives zero inter-atom spacing in Script and ScriptScript contexts

### Requirement: Cross-surface propagation of render-only symbol notation
The active `SymbolNotation` setting (default `Textbook`) SHALL propagate to Desktop Canvas, Pinned previews, `\backsim`/`\parallel` Palette icons (`\backsim` in `Relations` with bundled `Outline` and `Math` SVGs), Office bridge / Toggle TeX previews (read-only), Desktop Batch DOCX **To Modern MathType** previews, and `eqntide-cli` `--symbol-notation <textbook|ams>` (default `textbook`), keeping OMML, MTEF, and `\sim` canonical.

#### Scenario: Toggling symbol notation in Settings updates Desktop views immediately
- **WHEN** the user switches `Symbol notation` between `Textbook` and `AMS` in Desktop **Settings**
- **THEN** the Equation canvas, Pinned formula previews, and `\backsim`/`\parallel` Palette icons immediately re-render using the newly selected notation without restarting
- **AND** the `\sim` Palette icon and rendered `\sim` equations remain unchanged

#### Scenario: Office bridge renders Vietnamese previews read-only while keeping OMML and MTEF canonical
- **WHEN** an Office add-in requests snippet, batch, Toggle TeX, or session conversion (`omml`, `flat_opc_omml`, `mathtype`, `flat_opc_mathtype`, `picture`, `pptx_omml`, `emf`, `png`) with no settings file or `"symbol_notation": "textbook"` (or legacy `"vietnamese"`)
- **THEN** `eqntide-bridge` reads the setting read-only without modifying settings files and defaults to `Textbook` when absent
- **AND** EMF/PNG previews (including MathType OLE previews) reflect `Textbook` notation for `\backsim` and `\parallel` while leaving `\sim` unchanged
- **AND** OMML and MTEF payloads remain canonical (`∽` `U+223D`, `∼` `U+223C`, `∥` `U+2225`)

#### Scenario: Desktop Batch DOCX renders Vietnamese MathType previews while keeping OMML and MTEF canonical
- **WHEN** the user runs Batch DOCX conversion in Desktop with `Textbook` symbol notation active (default)
- **THEN** `To Modern MathType` outputs embed distinct `Textbook` EMF previews for `\backsim` and `\parallel` alongside canonical MTEF payloads
- **AND** `To OMML` outputs contain canonical `∽` (`U+223D`), `∼` (`U+223C`), and `∥` (`U+2225`)

#### Scenario: CLI accepts --symbol-notation with international default for MathType previews
- **WHEN** the user runs `eqntide-cli` on a `.docx` file with `--symbol-notation textbook`, `--symbol-notation ams`, or without `--symbol-notation` for `--to mathtype`
- **THEN** omitting `--symbol-notation` defaults to `textbook` notation (and legacy aliases `vietnamese` / `international` remain accepted)
- **AND** `textbook` embeds distinct textbook EMF/PNG previews for `\backsim` and `\parallel` alongside canonical MTEF (`U+223D` / `U+2225`)
- **AND** `--to omml` / `--to-omml` always emits canonical `Cambria Math` `U+223D` / `U+223C` / `U+2225`

### Requirement: Cap-height baseline-aligned rendering for triangle symbol
In EqnTide's bundled STIX Two Math renderer (Canvas, Pinned previews, EMF, PNG, and SVG), `△` (`U+25B3`, `\triangle`) SHALL render as a cap-height, baseline-aligned equilateral triangle (`y = [0, 662]` in 1000-upem units, uniform stroke width matching STIX Two Math's standard `68/1000 em` rule thickness) under both `International` and `Vietnamese` modes, while OMML and MathType MTEF exports SHALL continue encoding `U+25B3` unchanged.

#### Scenario: Triangle symbol aligns with capital letters in EqnTide previews and EMF
- **WHEN** `\triangle ABC` is rendered to Canvas, Pinned preview, EMF, PNG, or SVG under either `International` or `Vietnamese` mode
- **THEN** `△` sits on the baseline (`descent == 0`) with ascent matching capital `A` rather than extending above cap height or below the baseline
- **AND** OMML and MathType MTEF exports still encode `U+25B3`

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
