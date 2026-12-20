# Spec Delta

## ADDED Requirements

### Requirement: Persisted prerelease update preference
The desktop application SHALL persist `include_prerelease_updates` as a boolean in the active `settings.<version>.json`, defaulting missing or wrong-type values to `false` independently of other preferences. Changing the About checkbox SHALL save the value immediately and atomically and restore it on subsequent launches using the existing versioned migration and reconciliation behavior.

#### Scenario: New and existing installations default to stable updates
- **WHEN** no settings file exists or the stored settings omit `include_prerelease_updates`
- **THEN** the checkbox defaults to unchecked and update checks consider only stable releases
- **AND** other valid preferences are retained

#### Scenario: Opt-in survives restart
- **WHEN** the user enables the checkbox and restarts the same application version
- **THEN** the active settings file contains `include_prerelease_updates: true` and the checkbox is checked
- **AND** startup does not trigger an update check

#### Scenario: Opt-out survives restart
- **WHEN** the user disables a previously enabled checkbox and restarts
- **THEN** the active settings file contains `include_prerelease_updates: false` and the checkbox is unchecked

#### Scenario: Invalid preference resets only its own field
- **WHEN** `include_prerelease_updates` is a string, number, null, array, or object alongside other valid preferences
- **THEN** only the prerelease preference defaults to false while those other values are preserved

#### Scenario: Version migration retains the selected update policy
- **WHEN** first launch of a new application version migrates valid preferences from an older versioned settings file containing this boolean
- **THEN** the new settings file retains that value while leaving the old file intact

#### Scenario: Same-version schema reconciliation remains idle after normalization
- **WHEN** a same-version settings file first gains the missing preference with its false default
- **THEN** it is reconciled once according to existing persistence rules
- **AND** subsequent idle rendering and launches do not rewrite an unchanged preferences file
