# Spec Delta

## ADDED Requirements

### Requirement: Structured localized worker status messages and aligned locale code validation
Background worker status and error messages in the desktop application SHALL carry structured localization keys rather than reverse-matching raw English strings back into translation keys, and desktop build-time locale-code validation SHALL follow the same language-code syntax rule used by add-in localization tooling.

#### Scenario: Worker failures localize directly in active desktop language
- **WHEN** a session, batch, or background worker reports an error while the active desktop language is English, Vietnamese, or Russian
- **THEN** the desktop status bar renders the localized message from structured key/argument payloads without matching English string templates

#### Scenario: Desktop build and add-in tooling accept the same locale code format
- **WHEN** `locales/manifest.json` declares a valid lowercase locale code containing ASCII letters, digits, hyphens, or underscores
- **THEN** both desktop build-time code generation and add-in localization synchronization validate the code under the same rule
