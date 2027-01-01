# Physics equations

Use the Equation tab or paste a formula into LaTeX source. Equation conversion runs offline. The [example inventory](../crates/eqntide/tests/physics/forms.tsv) pairs each input with its provider and an equivalent expression showing the intended structure.

## Measurements

Enter `\qty{9.81}{\metre\per\second\squared}` for acceleration with a negative power. For a slash use `\qty[per-mode=symbol]{9.81}{\metre\per\second\squared}` or `\qty{9.81}{m/s^2}`. Use `\unit{kg.m.s^{-2}}` for units alone. Legacy `\SI` and `\si` take the same arguments. Prefix case matters. Write `\unit{mW}` for milliwatts or `\unit{MW}` for megawatts.

In symbol mode, `\unit[per-mode=symbol]{\per\second}` gives 1/s. Use `\unit[per-mode=symbol]{\joule\per\mole\per\kelvin}` for J/(mol K). Each `\per` applies to the next factor.

The supported siunitx subset accepts decimal points and commas, decimal point output by default, and local `output-decimal-marker={,}` or `output-decimal-marker=.`. Examples include `\num[output-decimal-marker={,}]{9,81}`, `\num{3.00e8}`, `\qty{12.3(4)}{\metre}`, `\ang{30;15;20}` and `\qty{25}{\degreeCelsius}`. Powers accept integers from −999 to 999 in braces or a single unbraced digit. Use `\per` before each inverse factor, with `\squared` or `\cubed` for powers two and three. Use `per-mode=power` for reciprocal powers.

In `\ang`, blank fields keep their positions. For example, `\ang{;30;15}` gives 30′15″ and `\ang{;;45}` gives 45″. An explicit zero remains visible.

Use `\qty[uncertainty-mode=separate]{9.81(2)}{\metre}` to show (9.81 ± 0.02) m. The digits in parentheses refer to the last digits of the value. The default `uncertainty-mode=compact` retains the parentheses. A scientific exponent applies to both the value and its uncertainty.

Use `\numrange{10}{20}`, `\qtyrange{20}{30}{\degreeCelsius}`, `\numlist{1;2}` or `\qtylist{1;2;3}{\volt}`. Each value gets its own unit. The default English words “to” and “and” follow siunitx independently of the interface language. Legacy `\SIrange` and `\SIlist` export as `\qtyrange` and `\qtylist`. Lists accept up to 64 nonempty items. Expanded ranges and lists are limited to 16 KiB.

Examples include `\unit{\femto\metre}` (fm), `\unit{\hecto\pascal}` (hPa) and `\unit{\tera\hertz}` (THz). The symbols h and T alone still mean hour and tesla. For light, radiation, mass and time use `\lux` (lx), `\lumen` (lm), `\becquerel` (Bq), `\gray` (Gy), `\sievert` (Sv), `\tonne` (t) or `\day` (d) inside the unit argument.

The [unit catalog](../crates/eqntide/src/catalog/units.rs) lists exact case-sensitive names and symbols. Unit names apply inside unit arguments. Ordinary variables keep their meaning.

### Formatting a measurement

- Use `\qty{85}{\percent}` and `\qty{1}{bar}`. The older `\bar` spelling still works inside a unit. Elsewhere it remains an overbar.
- Use `\qty[per-mode=fraction]{9.8}{\metre\per\second\squared}` for a stacked fraction. This mode expects named factors.
- `\num[group-digits=integer]{1234567}` groups integers of five or more digits. The supported group separators are `\,`, `{,}` and `.`. Use `group-digits=none` to disable grouping.
- `\num[round-mode=places,round-precision=2]{3.14159}` gives 3.14. Decimal rounding supports 0–64 places (default 2) without uncertainty, with ties rounded away from zero.
- For Vietnamese, use `\qtyrange[range-phrase={\text{ đến }}]{20}{30}{\degreeCelsius}`. Set `list-pair-separator` for two entries or `list-final-separator` for the last pair of a longer list. These fields accept simple words and punctuation, optionally wrapped in `\text{...}`. Use the wrapper to keep upright text and spaces in external LaTeX. The TeX engine and font must support the chosen characters.

## Reopening an equation

You can type aliases in Equation. When you commit or export a formula, EqnTide uses the primary commands. For example, `\vb{F}=\SI{5}{\newton}` becomes `\mathbf{F}=\qty{5}{\newton}`. The same rule applies to older aliases such as `\le` and `\to`, which become `\leq` and `\rightarrow`. Both `\vb*` and `\bm` become `\boldsymbol`. Commands such as `\abs`, `\norm` and `\braket` expand to explicit delimiters. Verified source keeps distinct commands such as `\qty`, `\unit` and `\dv`, along with surrounding groups and literal text.

MathType and editable EMF can store this normalized ASCII LaTeX in MTEF. EqnTide also normalizes verified aliases when reopening older equations. If the source is absent, cannot be stored, or no longer matches an edit, EqnTide reconstructs equivalent LaTeX from the equation. Word OMML always uses that structural route. For example, a measurement can return as a number, a thin space and an upright unit. Only EMF files containing readable MTEF equation data can be reopened as math.

## Vectors, derivatives and grouped expressions

The physics commands `\vb{F}`, `\vb*{\omega}` and the bm command `\bm{\alpha}` give bold Latin and Greek symbols. Use `\vec{F}` for an arrow, `\dot{x}` or `\ddot{x}` for time derivatives, and `\dd{t}`, `\dv[2]{x}{t}`, `\pdv{U}{x}` or `\pdv{f}{x}{y}` for explicit differentials and fractions. For fields use `\grad V`, `\divergence\vb{E}` or `\curl\vb{B}`. `\div` always means division here. Use `\quantity(x+y)`, `\abs{x}` or `\norm{\vb{v}}` for scalable delimiters. Equation reserves `\qty` for siunitx.

The physics forms `\va{F}` and `\vu{i}` add an arrow or hat to bold upright letters. Use `\va*{v}` and `\vu*{\alpha}` for bold italic symbols. Write `\va{F}\vdot\vu{i}` or `\va*{v}\cross\vu*{\alpha}` for bold product signs. Ordinary `\vec`, `\hat`, `\cdot` and `\times` keep their usual appearance.

Use `\dv*{x}{t}`, `\dv*[2]{x}{t}` or `\pdv*{f}{x}{y}` for inline derivatives with a slash. Remove the star for stacked fractions.

## Quantum and nuclear notation

Use `\bra{\psi}`, `\ket{\phi}`, `\braket{\psi}{\phi}`, `\expval{\hat{H}}{\psi}` and `\comm{\hat{x}}{\hat{p}}` with physics. The braket forms `\braket{\psi|\phi}` and `\Braket{\psi|A|\phi}` use one group with top-level separators. A nested expectation value in the repeated state argument is unsupported.

For isotopes, `{}^{235}_{92}\mathrm{U}`, `\prescript{235}{92}{\mathrm{U}}` (mathtools) and `\ce{^{235}_{92}U}` (mhchem version 4) place mass and charge to the left of the element. The nuclear subset accepts one- or two-letter element symbols with integer prescripts, optional integer coefficients, plus signs and one forward arrow. It does not interpret general chemistry syntax or validate physical constants, elements or reaction balance.

When compiling original LaTeX outside EqnTide, load the package listed for each example. Commands with conflicting providers need separate definitions. Canonical output uses standard and AMS notation where possible and can retain extensions such as `\prescript`.

Canvas commands and pasted LaTeX use the same verified source rules for package expressions. For example, inserting `\dv{\vb{v}}{t}` and then editing a neighboring term keeps `\dv{\mathbf{v}}{t}`. Editing the derivative itself can regenerate the changed portion from its math structure.

For standalone EMF, EqnTide can still save a vector picture if MathType cannot encode the equation, for example a matrix with 128 columns. A vector-only file has no editable formula. Exports requiring a MathType object report an encoding failure instead.

## Editing from the keyboard

Both Equation popups suggest `\SI`, `\si`, `\vb`, `\vb*` and `\bm` alongside the primary commands. In unit arguments they also offer `\meter` and `\liter`. Accepting a suggestion keeps its spelling in the draft. Committing or exporting uses the primary form. See the [alias reference](LATEX_ALIASES.md) for package requirements. Suggestion labels follow the desktop language. SI symbols retain their case and spelling.

In LaTeX source or the canvas command buffer, type `\qt` and accept the quantity suggestion. Enter a value, press Ctrl+Right and type `\ki` to find `\kilo`. Follow the prefix with a unit such as `\ohm`. In the canvas buffer press Enter again after filling the arguments to commit. A missing unit leaves the previous equation in place. The derivative list also offers a separate order slot.

## TikZ

The [default font settings](../crates/eqntide/src/tikz/font_packages.tex) load `tgtermes` for text, `newtxmath` for mathematics and `anyfontsize` for custom sizes when installed. XeLaTeX and LuaLaTeX select TeX Gyre Termes through `fontspec` when available, keeping `newtxmath` for math. These Times-style fonts approximate the STIX Two fonts in Equation. The preview and standalone TeX export use the same settings. Custom templates keep their own fonts.

The [built-in template](../crates/eqntide/src/tikz/alias_packages.tex) checks for `siunitx`, `physics`, `bm`, `braket`, `mhchem` v4, `mathtools`, `esint`, `yhmath` and `gensymb` with `textcomp`. Install the relevant TeX packages for the commands you use. The file guards keep ordinary diagrams usable if an optional provider is absent. The packages `mathabx` and `unicode-math` remain optional to avoid overriding the chosen fonts. EqnTide supplies compatible alternatives for the arc and grouping commands.

```latex
\begin{tikzpicture}
  \node at (0,0) {$\vb{F}=\qty{5}{\newton},\quad a\div b,\quad \divergence\vb{E}$};
  \node at (0,-1) {$\quantity(x+y),\quad \braket{a}{b},\quad \Braket{a|A|b}$};
\end{tikzpicture}
```

The default template reserves `\qty` for SI measurements and `\div` for division. Use `\quantity(...)` for scalable parentheses and `\divergence` for the vector operator. Both `\braket{a}{b}` and `\braket{a|b}` work. Exported TeX includes the same definitions used for preview, with no separate EqnTide style file.

An exact saved copy of the former built-in template loads with the new defaults. Custom templates keep their own packages. To retain custom settings, copy the optional package block before `\begin{document}` and omit any providers you already load. **Template → Reset** restores the entire built-in template. A full document beginning with `\documentclass` supplies its own preamble.

TikZ completion follows literal package signatures. Code definitions take precedence over template definitions, imported CWL and bundled package definitions. In a custom template loading both `physics` and `siunitx` without resolving `\qty`, completion leaves that command bare. Use `\SI` for an unambiguous measurement. Accepting a suggestion never changes the preamble or starts a compile.
