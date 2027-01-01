# Spec Delta

## ADDED Requirements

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
