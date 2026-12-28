## ADDED Requirements

### Requirement: Supported native distribution targets are exclusively Windows and Linux
Automated PR CI (`.github/workflows/ci.yml`), native packaging (`.github/workflows/build-native.yml`), tagged releases (`.github/workflows/release.yml`), and `scripts/packaging/package_native.py` SHALL target only Windows (`x64`) and Linux (`x64`), and SHALL NOT define any macOS workflow or accept `*-apple-darwin` packaging targets.

#### Scenario: PR CI, native packaging, and tagged releases exclude macOS runners and workflows
- **WHEN** a pull request targets `main`, native packaging runs, or a `v*` tag triggers `.github/workflows/release.yml`
- **THEN** no workflow under `.github/workflows/` schedules a `macos-*` job
- **AND** `release.yml` validates and publishes only the four Windows and Linux assets plus `SHA256SUMS.txt`

#### Scenario: Packaging script rejects macOS targets before staging
- **WHEN** `scripts/packaging/package_native.py` is invoked with any `*-apple-darwin` target (such as `aarch64-apple-darwin` or `x86_64-apple-darwin`)
- **THEN** the script exits non-zero with an unsupported-platform error before staging any files

## REMOVED Requirements

### Requirement: Manual-only macOS candidate workflow decoupled from PR CI and tagged releases
**Reason**: macOS support is removed completely from EqnTide because no macOS hardware is available for real-device testing.
**Migration**: Official builds and CI workflows target Windows (`x64`) and Linux (`x64`) exclusively; `.github/workflows/macos-candidate.yml` and macOS packaging scripts are removed.
