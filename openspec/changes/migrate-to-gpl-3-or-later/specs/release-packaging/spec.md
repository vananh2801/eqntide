# Spec Delta

## ADDED Requirements

### Requirement: Source rebuilds preserve release labels without Git
The documented offline rebuild procedure SHALL preserve the published release label in both native applications and the package version resolver without requiring Git history or inherited CI variables. Cargo versions SHALL remain clean `X.Y.Z` values.

#### Scenario: Rebuild a tagged archive on a clean host
- **WHEN** a recipient follows the archive instructions outside a Git checkout for `v1.0.1`, `v1.0.1-beta.1` or `v1.0.1-rc.1` with no pre-existing tag variables
- **THEN** the CLI, desktop and packaging tool report `1.0.1`, `1.0.1-beta.1` or `1.0.1-rc.1` respectively
- **AND** the workspace base version remains `1.0.1`

#### Scenario: A prerelease rebuild loses its suffix
- **WHEN** an archive for a beta or RC produces a stable label in either executable or the packaging tool
- **THEN** release validation fails before publication and reports the expected and observed labels

### Requirement: Release notes identify the exact source download
Generated release notes SHALL retain the selected changelog section body and provide exactly one direct link to the matching source archive. Packaged release documentation SHALL point to the same download.

#### Scenario: A release has both stable and prerelease entries
- **WHEN** notes are generated for `v1.0.1-beta.1` from a changelog containing stable and beta sections
- **THEN** the beta section body is preserved and the source link ends in `/releases/download/v1.0.1-beta.1/eqntide-1.0.1-beta.1-source.tar.xz`
- **AND** the stable section and stable download link are absent

#### Scenario: Generating stable notes more than once
- **WHEN** the release notes are regenerated for `v1.0.1`
- **THEN** the output contains the stable section and a single source link ending in `/releases/download/v1.0.1/eqntide-1.0.1-source.tar.xz` and the original changelog stays unchanged

## MODIFIED Requirements

### Requirement: Unified release artifact naming convention
The packaging pipeline SHALL emit native release artifacts using lowercase `eqntide-<release-version>-<os>-<arch>` naming with `x64` as the architecture label for 64-bit x86 builds, and SHALL NOT emit legacy `native-preview` prefixes, Rust target triples, or `README-WINDOWS.txt`. Each tagged release SHALL include one platform-independent `eqntide-<release-version>-source.tar.xz` archive.

#### Scenario: Windows release asset uses unified installer filename
- **WHEN** packaging runs for a 64-bit Windows build at release version `1.0.1`
- **THEN** the emitted Windows installer is named `eqntide-1.0.1-windows-x64-setup.exe` and no Windows `.zip` portable archive or `README-WINDOWS.txt` is produced

#### Scenario: Linux release assets use unified x64 filenames
- **WHEN** packaging runs for a 64-bit Linux build (`--format all`) at release version `1.0.1`
- **THEN** the emitted artifacts are named `eqntide-1.0.1-linux-x64.tar.gz`, `eqntide-1.0.1-linux-x64.deb`, and `eqntide-1.0.1-linux-x64.rpm`

#### Scenario: Stable and prerelease source archives remain distinct from installers
- **WHEN** the workflow prepares releases for `v1.0.1` and `v1.0.1-beta.1`
- **THEN** their source archives are named `eqntide-1.0.1-source.tar.xz` and `eqntide-1.0.1-beta.1-source.tar.xz` respectively
- **AND** the updater never selects either as a native installer, even if a matching portable asset is missing

### Requirement: Release publication emits and validates `SHA256SUMS.txt`
The release publication workflow and `scripts/packaging/check_release.py` SHALL generate, validate, and publish a `SHA256SUMS.txt` checksum manifest covering exactly the four native release assets (`.tar.gz`, `.deb`, `.rpm`, and `-setup.exe`) and the matching `-source.tar.xz` archive in standard `<64-hex>  <filename>` format alongside every GitHub Release.

#### Scenario: Release workflow attaches verified `SHA256SUMS.txt` with all native assets
- **WHEN** `.github/workflows/release.yml` publishes a tagged release
- **THEN** `SHA256SUMS.txt` is generated with SHA-256 digests for the four native downloads and the source archive, validated by `scripts/packaging/check_release.py --artifacts dist`, and uploaded as a release asset

#### Scenario: Missing or mismatched `SHA256SUMS.txt` fails release validation
- **WHEN** `scripts/packaging/check_release.py --artifacts dist` runs against artifacts whose `SHA256SUMS.txt` is missing, malformed, incomplete, or has a digest mismatch
- **THEN** validation fails with a non-zero exit code before GitHub Release publication

#### Scenario: A fifth download cannot be silently omitted
- **WHEN** all four native files and the matching source archive are present for a stable or prerelease build
- **THEN** the generated manifest contains exactly five unique entries including the source digest and validates successfully
- **AND** removing only the source entry or adding an unrelated entry causes validation to fail

#### Scenario: Source archive is absent or altered
- **WHEN** the matching source archive is missing, empty, duplicated in the manifest or has a different digest
- **THEN** release validation fails before publication with an error identifying the affected archive

### Requirement: Supported native distribution targets are exclusively Windows and Linux
Automated PR CI (`.github/workflows/ci.yml`), native packaging (`.github/workflows/build-native.yml`), tagged releases (`.github/workflows/release.yml`), and `scripts/packaging/package_native.py` SHALL target only Windows (`x64`) and Linux (`x64`), and SHALL NOT define any macOS workflow or accept `*-apple-darwin` packaging targets.

#### Scenario: PR CI, native packaging, and tagged releases exclude macOS runners and workflows
- **WHEN** a pull request targets `main`, native packaging runs, or a `v*` tag triggers `.github/workflows/release.yml`
- **THEN** no workflow under `.github/workflows/` schedules a `macos-*` job
- **AND** `release.yml` validates and publishes only the four Windows and Linux native assets, the platform-independent source archive and `SHA256SUMS.txt`

#### Scenario: Packaging script rejects macOS targets before staging
- **WHEN** `scripts/packaging/package_native.py` is invoked with any `*-apple-darwin` target (such as `aarch64-apple-darwin` or `x86_64-apple-darwin`)
- **THEN** the script exits non-zero with an unsupported-platform error before staging any files
