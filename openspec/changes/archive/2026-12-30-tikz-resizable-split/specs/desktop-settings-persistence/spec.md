# Spec Delta

## ADDED Requirements

### Requirement: Persisted TikZ column split ratio preference
The desktop application SHALL persist `tikz_split_ratio` in `settings.<version>.json` (`0.2..=0.8`, default `0.5`, snapped to `0.01`), participating in per-field fault-tolerant deserialization, SemVer migration, same-version reconciliation, and idle zero-write behavior. Dragging **Column scale** SHALL defer disk persistence until pointer release (zero writes while dragging or if unchanged), while discrete wheel, arrow, and direct-entry edits SHALL persist without blocking the UI thread.

#### Scenario: Default and valid persisted TikZ split ratio restore on launch
- **WHEN** no settings file exists, an existing settings file omits `tikz_split_ratio`, or a settings file stores a valid `tikz_split_ratio` such as `0.35`
- **THEN** omitted values default to `0.5` (`50/50`) and valid stored values restore the corresponding column split ratio on subsequent launches

#### Scenario: Out-of-range or invalid TikZ split ratio sanitizes independently
- **WHEN** a settings file contains `"tikz_split_ratio": 0.95`, `"tikz_split_ratio": 0.05`, or a wrong-type/non-finite value such as `"wide"` alongside other valid preferences
- **THEN** finite out-of-range numbers clamp into `0.2..=0.8` (snapped to `0.01`), wrong-type or non-finite values default to `0.5`, and all other valid preferences are preserved

#### Scenario: Versioned migration and same-version reconciliation preserve TikZ split ratio
- **WHEN** a newer application version migrates from an older `settings.<ver>.json` containing `tikz_split_ratio`, or an existing same-version file first gains the missing key
- **THEN** migration carries the validated value forward while leaving prior files untouched, same-version reconciliation writes the default `0.5` once on startup, and subsequent idle launches perform zero disk writes

#### Scenario: Dragging Column scale coalesces persistence to pointer release
- **WHEN** the user drags **Column scale** across multiple increments and releases the pointer
- **THEN** zero preference writes occur during the active drag, one atomic save occurs on release when the final ratio differs from the prior value, and zero writes occur if the user cancels or returns to the starting ratio
