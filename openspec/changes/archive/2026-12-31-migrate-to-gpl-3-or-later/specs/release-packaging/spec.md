# Spec Delta

## ADDED Requirements

### Requirement: Source rebuilds preserve release labels without Git
The documented rebuild procedure from a downloaded source archive SHALL preserve the published release label in both native applications and the package version resolver without requiring Git history or inherited CI variables. Cargo versions SHALL remain clean `X.Y.Z` values.

#### Scenario: Rebuild a tagged source archive outside Git
- **WHEN** a recipient follows the documented `EQNTIDE_BUILD_TAG` steps outside a Git checkout for `v1.0.1`, `v1.0.1-beta.1`, or `v1.0.1-rc.1` after fetching locked dependencies
- **THEN** `eqntide-cli --version`, `eqntide-desktop --version`, and `package_native.py --print-version` report `1.0.1`, `1.0.1-beta.1`, or `1.0.1-rc.1` respectively
- **AND** the workspace base version in `Cargo.toml` remains `1.0.1`

#### Scenario: Manual branch CI checks stable, beta, and RC labels
- **WHEN** `.github/workflows/build-native.yml` runs from a manual branch dispatch with `--check-channels`
- **THEN** `scripts/packaging/build_native.py` builds and verifies stable, beta, and RC version labels across the packager, CLI, and desktop binaries on both Linux and Windows before staging the requested version
- **AND** any label mismatch causes the build to fail before packaging

### Requirement: Release notes and packaged docs identify the exact source download
Generated release notes SHALL retain the selected changelog section body and provide exactly one direct link to the matching GitHub tag source ZIP archive. Packaged documentation SHALL point tagged builds to the same tag ZIP and untagged CI builds to the exact build commit ZIP.

#### Scenario: A release has both stable and prerelease entries
- **WHEN** `scripts/packaging/check_release.py --write-release-notes` generates notes for `v1.0.1-beta.1` from a changelog containing stable and beta sections
- **THEN** the beta section body is preserved and the appended source link ends in `/archive/refs/tags/v1.0.1-beta.1.zip`
- **AND** the stable section and stable download link are absent

#### Scenario: Generating stable notes more than once
- **WHEN** `scripts/packaging/check_release.py --write-release-notes` runs repeatedly for `v1.0.1`
- **THEN** the output contains the stable section and a single source link ending in `/archive/refs/tags/v1.0.1.zip`, and `CHANGELOG.md` remains unchanged

#### Scenario: Untagged CI packages link to the exact build commit source archive
- **WHEN** `scripts/packaging/package_native.py` stages documentation during an untagged CI run with `GITHUB_SHA` and `GITHUB_REPOSITORY` set
- **THEN** the staged `README.md` prepends a source link pointing to `https://github.com/<repo>/archive/<GITHUB_SHA>.zip`
