# Spec Delta

## MODIFIED Requirements

### Requirement: Unified notification trigger rules and ribbon-language fallback across all add-ins
Word, PowerPoint, WPS Writer, and WPS Presentation add-ins SHALL route user-facing notifications through a unified helper posting to `POST /dialog/notify` with a short timeout and fallback to a Unicode-safe host alert (`MessageBoxW` in VBA, `alert()` in WPS) localized into the active startup host session language (`en`, `vi`, or `ru`) when unreachable. All four add-ins SHALL stay silent when `Toggle LaTeX` converts 100% of found items.

#### Scenario: 100% successful Toggle LaTeX completes silently across all four add-ins
- **WHEN** `Toggle LaTeX` converts all found formulas or equations with zero skipped items and zero errors in Word, PowerPoint, WPS Writer, or WPS Presentation
- **THEN** the add-in completes without calling `/dialog/notify`, `MessageBoxW`, `MsgBox`, or `alert()`

#### Scenario: Partial or failed Toggle LaTeX opens the unified notice with counts and detail
- **WHEN** `Toggle LaTeX` skips unsupported items or encounters conversion or recovery errors in any add-in
- **THEN** the add-in posts a structured notice containing `found`, `converted`, and `skipped` counts plus error details to `/dialog/notify`, or displays the localized summary in the active desktop language via `MessageBoxW`/`alert()` if the bridge is unreachable

#### Scenario: Single-formula Toggle LaTeX failure reports full counts in both cursor and selection modes
- **WHEN** `Toggle LaTeX` fails to convert a single formula (whether the cursor is collapsed inside the formula or the formula is highlighted) in Word, PowerPoint, WPS Writer, or WPS Presentation
- **THEN** the add-in posts `code: "toggle_failed"` with `level: "error"`, `stats: { found: 1, converted: 0, skipped: 1 }`, and error detail to `/dialog/notify` (or includes the localized `Found` / `Converted` / `Skipped / Errors` counts in the offline fallback alert)

#### Scenario: Offline bridge falls back immediately to standardized English host alert
- **WHEN** an add-in triggers a pre-bridge validation notice or connection error while the local bridge is offline and the saved desktop language is English (or not yet set)
- **THEN** it falls back to `MessageBoxW`/`MsgBox` or `alert()` using standardized English wording without cold-starting EqnTide desktop just to display an error

#### Scenario: Offline bridge falls back immediately to a localized Unicode host alert
- **WHEN** an add-in triggers a pre-bridge validation notice or connection error while the local bridge is offline and the saved desktop language is Vietnamese or Russian
- **THEN** Word and PowerPoint VBA render the localized message and count labels through Win32 `MessageBoxW` without Windows ANSI codepage corruption (`???`), and WPS Writer and WPS Presentation render the localized UTF-8 text through `alert()` without cold-starting EqnTide desktop just to display an error
