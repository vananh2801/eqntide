# latex-command-standardization Specification

## Purpose

Defines canonical, standard-aligned LaTeX parsing, normalization across MathML/OMML/MTEF representations, and explicit LaTeX serialization while retaining MathML/OMML-only and legacy extension commands.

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
