# Spec Delta

## ADDED Requirements

### Requirement: LaTeX provenance classification for shared math commands
The shared equation command catalog SHALL classify each math command by its real LaTeX provenance (`Core`, `Ams`, `CtanPackage`, or `CompatMacro`) and TikZ argument-frame arity so downstream editors can share one authoritative math inventory while distinguishing native TeX/LaTeX commands from package-dependent and MathType/OMML compatibility commands.

#### Scenario: Standard, package, and compatibility commands expose accurate provenance
- **WHEN** a consumer queries the shared math catalog for `\frac`, `\leqslant`, `\cancel`, and `\enclose`
- **THEN** `\frac` is classified as `Core` with two braced arguments, `\leqslant` as `Ams`, `\cancel` as `CtanPackage("cancel")` with one braced argument, and `\enclose` as `CompatMacro` with two braced arguments

## MODIFIED Requirements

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
