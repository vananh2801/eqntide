# Spec Delta

## ADDED Requirements

### Requirement: Additional case-sensitive unit vocabulary
The shared unit vocabulary SHALL support femto, hecto and tera prefixes and the named and literal forms of lux, lumen, becquerel, gray, sievert, tonne and day.

#### Scenario: Prefix case and collisions
- **WHEN** the user enters `\unit{\femto\metre}`, `\unit{\hecto\pascal}`, `\unit{\tera\hertz}`, `\unit{h}` and `\unit{T}`
- **THEN** the upright symbols are fm, hPa, THz, h and T respectively

#### Scenario: Photometry, radiation, mass and time
- **WHEN** each of `\lux`, `\lumen`, `\becquerel`, `\gray`, `\sievert`, `\tonne` and `\day` is used inside `\unit`
- **THEN** the symbols match lx, lm, Bq, Gy, Sv, t and d respectively
- **AND** unit completion stays local and ordinary mathematical variables retain their meaning
