# engine-science-notation Specification

## Purpose

Defines scientific notation support (currently physics and siunitx, extensible to chemistry and related packages) across parsing, catalog, conversion, and verification.

## Requirements

### Requirement: Quantities and unit expressions
The equation editor and conversion services SHALL interpret the supported `siunitx` forms `\qty`, `\unit`, `\SI` and `\si` with upright unit symbols, case-sensitive prefixes, explicit powers and a thin gap between a value and its unit. Unmarked mathematical identifiers SHALL retain their original meaning. For named factors in `per-mode=symbol`, EqnTide SHALL use one slash for all inverse factors, supply 1 for an empty numerator and enclose a multi-factor denominator in parentheses.

#### Scenario: Acceleration in two unit styles
- **WHEN** a user enters `\qty{9.81}{\metre\per\second\squared}` or `\SI{9.81}{\metre\per\second\squared}`
- **THEN** both produce the same value followed by upright m and s with exponent −2 on s
- **AND** `\qty[per-mode=symbol]{9.81}{\metre\per\second\squared}` and `\qty{9.81}{m/s^2}` use a slash and positive exponent 2 on s

#### Scenario: Unit case and scope
- **WHEN** the input contains `m=\qty{2}{\kilogram}`, `\unit{kg.m.s^{-2}}`, `\si{\kilo\ohm}`, `\unit{\micro\farad}`, `\unit{mW}` or `\unit{MW}`
- **THEN** the mass variable remains italic, the unit factors retain their powers, and kg, kΩ, microfarads, milliwatts and megawatts remain distinct
- **AND** plain `m`, `s`, `V`, `A` and `ms` outside unit arguments retain ordinary math behavior

#### Scenario: Common school measurements
- **WHEN** a user combines the seven SI base units with supported prefixes or uses Hz, N, Pa, J, W, C, V, Ω, F, T, H, Wb, eV, L, min, h or `\degreeCelsius`
- **THEN** the documented literal and named forms agree on the unit symbol and case
- **AND** `\qty{25}{\degreeCelsius}` has a gap before °C while `\ang{25}` attaches its degree mark to 25

#### Scenario: Reciprocal without a numerator
- **WHEN** a user enters `\unit[per-mode=symbol]{\per\second}` or `\si[per-mode=symbol]{\per\second}`
- **THEN** the result is 1/s with an upright s
- **AND** a following `\unit{\per\second}` still displays s⁻¹

#### Scenario: Compound denominator
- **WHEN** the input is `\unit[per-mode=symbol]{\joule\per\mole\per\kelvin}`
- **THEN** the result is J/(mol K) with a thin space between the upright denominator factors
- **AND** using the same units and option with `\qty` or `\SI` preserves the value and thin gap before J

#### Scenario: Powers and factor order
- **WHEN** a user enters `\unit[per-mode=symbol]{\kilogram\per\second\squared\metre\per\kelvin}`
- **THEN** the result is kg m/(s² K) with the exponent attached only to s and the original order preserved within each side

### Requirement: Numbers, uncertainty and angles
EqnTide SHALL accept decimal point and comma input, signed scientific exponents and compact uncertainties in `\num` and quantity values. It SHALL honor explicit `output-decimal-marker` and preserve significant digits. Angle components SHALL remain distinguishable from temperature units. In `\ang`, EqnTide SHALL omit blank fields without shifting the remaining marks and SHALL retain explicit zeros. At least one field MUST contain a valid number.

#### Scenario: Vietnamese decimal markup
- **WHEN** the source contains `\qty[output-decimal-marker={,}]{9.81}{m/s^2}` or `\num[output-decimal-marker={,}]{9,81}`
- **THEN** the number displays as 9,81 without punctuation spacing and the option has no effect on following expressions

#### Scenario: Scientific notation and uncertainty
- **WHEN** the user types `\qty{1.602e-19}{\coulomb}`, `\num{3.00e8}` or `\qty{12.3(4)}{\metre}`
- **THEN** exponents −19 and 8 appear on base ten after a multiplication sign, both trailing zeros survive and the uncertainty stays attached to 12.3 as (4)

#### Scenario: Sexagesimal angle
- **WHEN** the user enters `\ang{30;15;20}`
- **THEN** the result has degree, prime and double prime marks on 30, 15 and 20 respectively

#### Scenario: Partial angles
- **WHEN** the inputs are `\ang{;30;15}`, `\ang{;;45}`, `\ang{12;;5}` and `\ang{12;0;}`
- **THEN** they display 30′15″, 45″, 12°5″ and 12°0′ respectively

#### Scenario: Local decimal marker in seconds
- **WHEN** the user enters `\ang[output-decimal-marker={,}]{;;4.50}+\ang{1.5}`
- **THEN** the result displays 4,50″ + 1.5° without punctuation spacing

#### Scenario: Invalid angle fields
- **WHEN** the input is `\ang{;;}`, `\ang{;x;15}` or `\ang{1;2;3;}`
- **THEN** parsing fails without producing a partial angle

### Requirement: Vectors and differential operators
EqnTide SHALL accept `\vb`, `\vb*`, `\bm`, `\dd`, `\dv`, `\pdv`, `\grad`, `\divergence`, `\curl`, `\abs`, `\norm` and `\quantity(...)` alongside existing arrow, dot and double-dot accents. It SHALL preserve operator order, argument scope and vector styling.

#### Scenario: Derivative order and variable
- **WHEN** a user enters `\dv{x}{t}`, `\dv[2]{x}{t}`, `\pdv{U}{x}`, `\pdv[2]{f}{x}` or `\pdv{f}{x}{y}`
- **THEN** the fraction distinguishes upright ordinary differentials from partial differentials and the numerator order matches the denominator order including both variables in the mixed case

#### Scenario: Mechanical and field equations
- **WHEN** a user enters `\vec{F}=m\vec{a}`, `\vb{F}=m\vb{a}`, `\vb*{\omega}`, `\bm{\alpha}`, `\dot{x}`, `\ddot{x}`, `\int v\,\dd{t}`, `\grad V`, `\divergence\vb{E}` or `\curl\vb{B}`
- **THEN** arrows, upright bold Latin vectors, bold Greek symbols, time accents and upright differential d remain distinct
- **AND** gradient, divergence and curl use nabla alone, nabla with a dot and nabla with a cross respectively

#### Scenario: Grouped arguments
- **WHEN** input contains `\abs{x}`, `\norm{\vb{v}}` or `\quantity(\frac{a}{b})`
- **THEN** single bars, double bars and parentheses enclose their full argument with matching heights

### Requirement: Quantum and nuclear expressions
EqnTide SHALL support Dirac notation, expectation values and commutators, plus isotope prescripts and simple nuclear reactions in the supported `mhchem` subset.

#### Scenario: Quantum states and operators
- **WHEN** an author enters `\bra{\psi}`, `\ket{\phi}`, `\braket{\psi}{\phi}`, `\braket{\psi|\phi}`, `\Braket{\psi|A|\phi}`, `\expval{\hat{H}}{\psi}` or `\comm{\hat{x}}{\hat{p}}`
- **THEN** fence direction, separator count, accents, operand order and the repeated state around the expectation operator survive as editable components

#### Scenario: Nuclides and a reaction
- **WHEN** a user enters `{}^{235}_{92}\mathrm{U}`, `\prescript{235}{92}{\mathrm{U}}` or `\ce{^{235}_{92}U}`
- **THEN** each has 235 at upper left and 92 at lower left of upright U
- **AND** `\ce{^{238}_{92}U -> ^{234}_{90}Th + ^{4}_{2}He}` preserves all three isotope labels, the reaction direction and the plus sign

#### Scenario: Nuclides with right-hand indices and charge
- **WHEN** the input is `{}^{235}_{92}\mathrm{U}_{2}^{+}` or `\ce{_{92}^{235}U}^{+}_{2}`
- **THEN** all four indices share the upright U using the same script structure as a mathematical variable
- **AND** canonical LaTeX is `\prescript{235}{92}{\mathrm{U}}_{2}^{+}`

### Requirement: Separate measurement uncertainty
The existing number and quantity commands SHALL accept `uncertainty-mode=separate` for compact digit uncertainties, scale the error to the precision of the value and apply the decimal marker locally. The default and explicit `compact` mode SHALL preserve compact notation.

#### Scenario: Quantity and shared exponent
- **WHEN** the user enters `\qty[uncertainty-mode=separate]{9.81(2)}{\metre}` or `\num[uncertainty-mode=separate,output-decimal-marker={,}]{1.20(3)e5}`
- **THEN** the results are (9.81 ± 0.02) m and (1,20 ± 0,03) × 10⁵ with editable digits
- **AND** a following `\num{1.20(3)}` retains the dot and compact uncertainty

### Requirement: Measurement ranges and lists
Equation SHALL accept siunitx `\numrange`, `\qtyrange`, `\numlist` and `\qtylist` with the default English separators, repeated units and local options. Legacy `\SIrange` and `\SIlist` SHALL use equivalent quantity forms.

#### Scenario: Range with a unit
- **WHEN** the user enters `\qtyrange{20}{30}{\degreeCelsius}` or `\numrange{10}{20}`
- **THEN** the output reads 20 °C to 30 °C or 10 to 20 respectively, with upright text and units

#### Scenario: Semicolon-separated lists
- **WHEN** the user enters `\qtylist{1;2;3}{\volt}` or `\numlist{1;2}`
- **THEN** the output reads 1 V, 2 V and 3 V or 1 and 2 respectively
- **AND** unit completion is available in the unit argument only

#### Scenario: Invalid input
- **WHEN** an endpoint, list item or required unit is blank or the mode is unsupported
- **THEN** the parser reports an error without returning a partial measurement

### Requirement: Additional case-sensitive unit vocabulary
The shared unit vocabulary SHALL support femto, hecto and tera prefixes and the named and literal forms of lux, lumen, becquerel, gray, sievert, tonne and day.

#### Scenario: Prefix case and collisions
- **WHEN** the user enters `\unit{\femto\metre}`, `\unit{\hecto\pascal}`, `\unit{\tera\hertz}`, `\unit{h}` and `\unit{T}`
- **THEN** the upright symbols are fm, hPa, THz, h and T respectively

#### Scenario: Photometry, radiation, mass and time
- **WHEN** each of `\lux`, `\lumen`, `\becquerel`, `\gray`, `\sievert`, `\tonne` and `\day` is used inside `\unit`
- **THEN** the symbols match lx, lm, Bq, Gy, Sv, t and d respectively
- **AND** unit completion stays local and ordinary mathematical variables retain their meaning

### Requirement: Physics vector accents and products
The editor and conversions SHALL support physics `\va` and `\vu` with an optional star, plus `\vdot` and `\cross`. Ordinary `\vec`, `\hat`, `\cdot` and `\times` SHALL keep their existing meanings.

#### Scenario: Vector styling and order
- **WHEN** a user enters `\va{F}\vdot\vu{i}` or `\va*{v}\cross\vu*{\alpha}`
- **THEN** the first operand has an arrow and the second a hat, with bold upright Latin for plain forms and bold italic symbols for starred forms
- **AND** the dot and cross match the bold product signs of physics

### Requirement: Inline derivative notation
Starred `\dv*` and `\pdv*` SHALL use the same argument order and differential symbols as the supported unstarred forms with a slash in place of a stacked fraction.

#### Scenario: Ordinary and mixed orders
- **WHEN** the input is `\dv*[2]{x}{t}+\pdv*{f}{x}{y}`
- **THEN** the result displays d²x/dt² + ∂²f/∂x∂y with upright ordinary differentials and editable powers
- **AND** a following `\dv{x}{t}` still uses a stacked fraction

### Requirement: Legible hat accents
EqnTide SHALL draw a pointed hat with visible clearance and reserve its height in nested layouts.

#### Scenario: Compact and wide bases
- **WHEN** the user renders `\hat{x}`, `\hat{B}` and `\widehat{ABC}`
- **THEN** the apex rises above both ends and the wide accent spans its base without touching it

### Requirement: Local measurement presentation
Measurements SHALL accept percent and bar, named fractional units, integer grouping, decimal rounding and local text separators using siunitx syntax.

#### Scenario: Scoped formatting
- **WHEN** a quantity uses per-mode=fraction or a range overrides range-phrase
- **THEN** only that expression uses the fraction or custom separator

### Requirement: Combined school equations
Conversions SHALL preserve editable operators, scripts and accents across repeated OMML and MTEF conversions.

#### Scenario: Ordinary products
- **WHEN** a formula with vector factors and an ordinary dot or cross is converted twice
- **THEN** the operator remains distinct from punctuation and letters

### Requirement: Legible vector, arrow, dot, tilde, bar and nested accents
EqnTide SHALL render single, wide, scripted, and nested over-accents—including vector arrows, bidirectional arrows, time-derivative dots, tildes, overbars, and stacked marks—with clear separation from their bases, balanced centering over italic and multi-character content, and preserved editable structure across OMML and MathType conversions.

#### Scenario: Single, wide, and nested accents clear their bases
- **WHEN** the user renders `\vec{F}`, `\vec{v}`, `\vec{\omega}`, `\overrightarrow{AB}`, `\overleftrightarrow{AB}`, `\dot{x}`, `\ddot{x}`, `\ddot{\theta}`, `\tilde{x}`, `\widetilde{ABC}`, `\bar{x}`, `\overline{AB}`, and `\dot{\vec{r}}`
- **THEN** compact marks stay centered above single glyphs, wide marks span their full multi-character base, and stacked marks in `\dot{\vec{r}}` remain vertically separated and aligned above `r` while preserving P4 hat geometry

#### Scenario: Accented bases with scripts avoid collisions and survive roundtrips
- **WHEN** expressions such as `\vec{F}_{12}`, `\hat{x}^2`, and `\dot{\vec{r}}` are rendered and converted across LaTeX, OMML, MathType OLE, and EMF (including source-free recovery)
- **THEN** attached subscripts and superscripts do not collide with the accent or base glyph
- **AND** every converted form preserves its editable accent and script structure

### Requirement: Editable conversion across four formats
For each supported physics form, EqnTide SHALL preserve an equivalent editable equation on every directed conversion between LaTeX, OMML, MathType and EMF with readable MTEF. Each supported export SHALL work offline. Every return path SHALL preserve values, signs, significant digits, unit case and spacing, styles, scripts, fraction structure, accents, fences and operators.

#### Scenario: Independent source and destination pairs
- **WHEN** each format is used as input, exported to each of the other three formats and converted back
- **THEN** the reopened equation retains the expected structure and appearance even when checked independently of saved LaTeX
- **AND** editing a coefficient or exponent and converting again updates that component without changing unrelated terms

#### Scenario: A worksheet moves between applications
- **WHEN** a worksheet containing Vietnamese text, `g=\qty[output-decimal-marker={,}]{9.81}{m/s^2}`, an accented vector and a mixed partial derivative goes through DOCX batch conversion from OMML to MathType and back
- **THEN** surrounding text, number and order of equations, decimal spacing, unit powers, vector accents and derivative operands survive
- **AND** Insert Equation, Edit Equation and Toggle LaTeX agree with the corresponding single-equation conversions

### Requirement: Source recovery follows the current equation
EqnTide SHALL prefer representable verified LaTeX in MathType and MTEF-bearing EMF. For OMML and missing, stale or unrepresentable source it SHALL generate equivalent parseable LaTeX from the current body. No conversion SHALL require custom OMML metadata or an intact source comment to reconstruct supported math.

#### Scenario: Verified package source
- **WHEN** an unchanged `\qty{4.7}{\kilo\ohm}` is saved as MathType or EMF and reopened with its verified source
- **THEN** LaTeX export returns the original command and arguments
- **AND** an edit outside this group preserves the unaffected group when it can still be verified

#### Scenario: Source lost or stale
- **WHEN** the body now contains 5.6 instead of 4.7, the source comment is removed, source includes non-storable Vietnamese text, or the equation passes through OMML alone
- **THEN** export describes the current body including its actual value, text and unit, and re-parsing that LaTeX yields equivalent math
- **AND** an outdated source cannot overwrite an external edit

### Requirement: EMF visual and embedded equation integrity
Every supported physics EMF export SHALL contain a vector rendering and readable MTEF for the same equation. Paired MathType OLE and EMF SHALL contain identical MTEF bytes. Failure to encode required equation data SHALL be reported before reporting editable export success.

#### Scenario: Standalone and embedded pictures
- **WHEN** an equation containing a fraction, a long vector, a negative power, a unit gap and isotope prescripts is exported standalone and as a MathType preview
- **THEN** both pictures show complete glyphs with correct baseline placement and no clipping or missing accents at the chosen font size
- **AND** decoding each picture alone recovers the editable equation and the paired preview payload equals the OLE payload

#### Scenario: Unreadable picture
- **WHEN** an external EMF lacks readable MTEF or contains a malformed payload
- **THEN** conversion of that picture alone reports the missing or invalid equation data and leaves the original intact

### Requirement: Observable package compatibility
Each documented form SHALL have a reproducible comparison against its actual LaTeX provider with explicit options and a verification of all supported output formats. Package comparisons SHALL account for different fonts while preserving mathematical and typographical distinctions.

#### Scenario: A supported form is checked for publication
- **WHEN** a command is added to the supported equation inventory
- **THEN** its reference records the package version, input and expected notation, and checks cover the four formats including comment-free decoding and visual output
- **AND** missing reference tools are reported separately from successful comparisons

### Requirement: Compatibility of general vector export
General EMF export SHALL retain the vector-only fallback for drawable equations exceeding MTEF capabilities. Supported physics equations SHALL still embed readable data. Exports promising editable MathType objects SHALL fail if encoding fails.

#### Scenario: Oversized matrix
- **WHEN** a drawable matrix exceeds the MTEF dimension limit
- **THEN** standalone vector export succeeds without an invalid payload and editable MathType conversion reports an error
