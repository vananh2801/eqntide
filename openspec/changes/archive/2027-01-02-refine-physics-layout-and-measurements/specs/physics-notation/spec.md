# Spec Delta

## ADDED Requirements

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
