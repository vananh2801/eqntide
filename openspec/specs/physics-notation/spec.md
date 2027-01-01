# physics-notation Specification

## Purpose

Define the LaTeX forms that authors can use offline for physical measurements, mechanics, field equations, quantum states and nuclear notation.

## Requirements

### Requirement: Quantities and unit expressions
The equation editor and conversion services SHALL interpret the supported `siunitx` forms `\qty`, `\unit`, `\SI` and `\si` with upright unit symbols, case-sensitive prefixes, explicit powers and a thin gap between a value and its unit. Unmarked mathematical identifiers SHALL retain their original meaning.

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

### Requirement: Numbers, uncertainty and angles
EqnTide SHALL accept decimal point and comma input, signed scientific exponents and compact uncertainties in `\num` and quantity values. It SHALL honor explicit `output-decimal-marker` and preserve significant digits. Angle components SHALL remain distinguishable from temperature units.

#### Scenario: Vietnamese decimal markup
- **WHEN** the source contains `\qty[output-decimal-marker={,}]{9.81}{m/s^2}` or `\num[output-decimal-marker={,}]{9,81}`
- **THEN** the number displays as 9,81 without punctuation spacing and the option has no effect on following expressions

#### Scenario: Scientific notation and uncertainty
- **WHEN** the user types `\qty{1.602e-19}{\coulomb}`, `\num{3.00e8}` or `\qty{12.3(4)}{\metre}`
- **THEN** exponents −19 and 8 appear on base ten after a multiplication sign, both trailing zeros survive and the uncertainty stays attached to 12.3 as (4)

#### Scenario: Sexagesimal angle
- **WHEN** the user enters `\ang{30;15;20}`
- **THEN** the result has degree, prime and double prime marks on 30, 15 and 20 respectively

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
