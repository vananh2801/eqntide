# Spec Delta

## MODIFIED Requirements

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
