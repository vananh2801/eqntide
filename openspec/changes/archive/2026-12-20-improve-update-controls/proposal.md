# Proposal

## Why

The About download UI spends an extra row on a progress bar, and users cannot opt into newer prerelease builds. Part IV of `todo.txt` requests a compact download row and a persistent choice to include prereleases without offering equal or older versions.

## What Changes

- Remove the download progress bar; place Cancel alongside the download text with vertical centering and display all byte counts in MB rounded to one decimal place.
- Add an `Include prerelease updates` checkbox below the update check controls, defaulting to off and persisting across restarts.
- When enabled, evaluate both stable releases and prereleases and offer the highest eligible version strictly above the running version using full SemVer precedence.
- Preserve stable-only checks when disabled, including upgrades from a prerelease to the stable release of the same core version.
- Keep checking explicitly initiated by the user. Changing the checkbox saves the preference and clears stale check results without starting a network request.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-update-check`: Compact download feedback, prerelease opt-in, release selection, and full version identity.
- `desktop-settings-persistence`: Persist and validate the prerelease preference with a safe false default.

## Impact

Affects desktop About rendering, update metadata selection and workers, settings schema, update and UI tests, and update documentation. Reuse `eqntide::version::SemVer`; no new dependency or version bump is needed. Preserve the existing download verification and installer handoff, including the in-progress macOS support change. Release publication rules and unrelated TODO sections remain outside this change.
