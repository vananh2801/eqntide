# release-packaging Specification

## Purpose

Defines unified release asset naming, tag-aware pre-release filename versioning, Windows installer-only output, and Linux package identity and upgrade continuity for EqnTide native distributions.

## Requirements

### Requirement: Unified release artifact naming convention
The packaging pipeline SHALL emit release artifacts using lowercase `eqntide-<release-version>-<os>-<arch>` naming with `x64` as the architecture label for 64-bit x86 builds, and SHALL NOT emit legacy `native-preview` prefixes, Rust target triples, or `README-WINDOWS.txt`.

#### Scenario: Windows release asset uses unified installer filename
- **WHEN** packaging runs for a 64-bit Windows build at release version `1.0.1`
- **THEN** the emitted Windows installer is named `eqntide-1.0.1-windows-x64-setup.exe` and no Windows `.zip` portable archive or `README-WINDOWS.txt` is produced

#### Scenario: Linux release assets use unified x64 filenames
- **WHEN** packaging runs for a 64-bit Linux build (`--format all`) at release version `1.0.1`
- **THEN** the emitted artifacts are named `eqntide-1.0.1-linux-x64.tar.gz`, `eqntide-1.0.1-linux-x64.deb`, and `eqntide-1.0.1-linux-x64.rpm`

### Requirement: Tag-aware pre-release version in artifact filenames
When building or packaging from a release tag whose `X.Y.Z` base matches the workspace crate manifests and includes a valid pre-release suffix (such as `v1.0.1-beta.1`), the packaging pipeline SHALL embed the full `X.Y.Z-<suffix>` string in output filenames and the Windows installer display version while keeping `Cargo.toml` manifests at clean `X.Y.Z`.

#### Scenario: Pre-release tag populates asset filenames
- **WHEN** packaging runs with matching release tag `v1.0.1-beta.1` and crate version `1.0.1`
- **THEN** the emitted filenames use `1.0.1-beta.1` (for example `eqntide-1.0.1-beta.1-windows-x64-setup.exe` and `eqntide-1.0.1-beta.1-linux-x64.deb`)

#### Scenario: Untyped or mismatched tag falls back to crate version
- **WHEN** packaging runs without a tag or with a tag whose `X.Y.Z` base does not match the crate manifests
- **THEN** the emitted filenames use the clean crate `X.Y.Z` version

#### Scenario: Linux DEB and RPM internal metadata remain valid for pre-release builds
- **WHEN** `.deb` and `.rpm` packages are built for a pre-release tag such as `v1.0.1-beta.1`
- **THEN** internal DEB `Version` (`1.0.1~beta.1`) and RPM `Version`/`Release` (`1.0.1` / `0.beta.1`) stay valid for `dpkg-deb` and `rpmbuild` and sort strictly lower than the subsequent `1.0.1` stable package

### Requirement: Windows installer-only distribution
Windows distribution packaging SHALL stage the files required by the NSIS installer without creating a portable `.zip` archive or standalone `README-WINDOWS.txt` release asset.

#### Scenario: Windows packaging skips portable archive and readme
- **WHEN** the packaging script runs for a Windows target and NSIS builds the installer
- **THEN** only `eqntide-<release-version>-windows-x64-setup.exe` is produced as a distributable Windows release asset

### Requirement: Linux package identity and upgrade continuity
Linux `.deb` and `.rpm` packages and desktop entries SHALL use the `eqntide` package name and `EqnTide` desktop entry name, and SHALL declare upgrade/replacement relationships for prior `eqntide-native-preview` and `eqn-tide` packages.

#### Scenario: Upgrading from eqntide-native-preview replaces the legacy package cleanly
- **WHEN** a user installs `eqntide-<version>-linux-x64.deb` or `eqntide-<version>-linux-x64.rpm` on a system with `eqntide-native-preview` installed
- **THEN** the package metadata (`Conflicts`/`Replaces`/`Provides` in DEB; `Provides`/`Obsoletes` in RPM) replaces `eqntide-native-preview` cleanly without file ownership conflicts

### Requirement: Packaging resolves the version from a workspace-only root
Native packaging and release validation SHALL resolve the clean `X.Y.Z` base version from `[workspace.package].version` in the repository root manifest when that manifest has no `[package]` table. Member inheritance SHALL not change the existing tag-derived release label or artifact naming behavior.

#### Scenario: The virtual workspace supplies a valid base version
- **WHEN** the root manifest declares `[workspace.package].version = "1.6.1"` without a `[package]` table and all workspace members inherit that version
- **THEN** release validation succeeds and packaging uses `1.6.1` as its base version

#### Scenario: An inherited base version supports a matching prerelease tag
- **WHEN** the inherited base version is `1.6.1` and the selected release tag is `v1.6.1-beta.1`
- **THEN** artifact names and the installer display version use `1.6.1-beta.1`, DEB metadata uses `1.6.1~beta.1`, and RPM metadata uses version `1.6.1` with release `0.beta.1`
- **AND** all compiled package versions remain the clean inherited base version

#### Scenario: The workspace base version is missing or invalid
- **WHEN** the root workspace version is missing or includes a prerelease suffix, build metadata, or another non-`X.Y.Z` value
- **THEN** packaging and release validation fail with an actionable error before staging output

### Requirement: Release validation checks version inheritance across every workspace member
Release validation SHALL require every workspace member, including both applications and all three libraries, to inherit the workspace version. Missing members, unreadable manifests, explicit member version overrides, and inconsistent resolved versions SHALL fail validation before package staging.

#### Scenario: Every product package is checked despite the CLI default member
- **WHEN** release validation runs with CLI selected as the default workspace member
- **THEN** it still validates `eqntide`, `eqntide-editor`, `eqntide-bridge`, `eqntide-cli`, and `eqntide-desktop`

#### Scenario: A member opts out of inheritance
- **WHEN** any workspace member declares an explicit package version instead of inheriting the workspace version, even if its value currently matches
- **THEN** release validation fails and identifies that member's manifest and the required inheritance declaration

#### Scenario: A new member or a broken member declaration cannot bypass validation
- **WHEN** a workspace member is added or a declared member manifest is missing, unreadable, or has an unresolved version
- **THEN** the validator includes the added member or fails on the invalid declaration rather than silently checking only a hardcoded subset

### Requirement: Windows all-user installation with per-user session setup
The Windows NSIS installer SHALL install EqnTide machine-wide into 64-bit Program Files (`$PROGRAMFILES64\EqnTide`) with `RequestExecutionLevel admin`, `SetRegView 64`, `SetShellVarContext all`, and `HKLM` protocol/uninstaller registrations, while registering a per-user login hook under `HKLM\Software\Microsoft\Windows\CurrentVersion\Run` so each Windows user receives per-user Office/WPS add-ins and per-user bridge startup without running a machine-wide bridge service.

#### Scenario: Installing on Windows registers machine-wide files and per-user session hook
- **WHEN** an administrator runs `eqntide-<version>-windows-x64-setup.exe`
- **THEN** binaries, fonts, icons, templates, and scripts are installed under `$PROGRAMFILES64\EqnTide`, URI and Uninstall metadata are written to 64-bit `HKLM`, All Users shortcuts are created, and `HKLM\Software\Microsoft\Windows\CurrentVersion\Run` registers the hidden per-user session setup launcher

#### Scenario: Another Windows account logging in receives per-user add-ins and bridge startup
- **WHEN** a different Windows user logs in after all-user installation
- **THEN** the per-user login hook installs or synchronizes Word, PowerPoint, and WPS add-ins into that user's `%APPDATA%` and ensures that user's per-user bridge is running without overwriting unrelated third-party add-ins

### Requirement: Automatic retirement of legacy per-user Windows installations
When upgrading on Windows from a legacy per-user installation (`<= v1.10.0` under `%LOCALAPPDATA%\Programs\EqnTide`), the all-user installer and per-user session hook SHALL cleanly stop legacy processes and remove stale `HKCU` URI/uninstall keys, per-user shortcuts, legacy Startup bridge scripts, and the legacy binary folder while preserving `%APPDATA%\eqntide\EqnTide\config\` preferences.

#### Scenario: Upgrading from v1.10.0 per-user install avoids duplicate entries and stale URI routing
- **WHEN** a user with an existing `%LOCALAPPDATA%\Programs\EqnTide` installation runs the all-user installer
- **THEN** legacy processes are stopped, `HKCU\Software\Classes\eqntide`, `HKCU\...\Uninstall\EqnTide`, old per-user shortcuts, and `%LOCALAPPDATA%\Programs\EqnTide` are removed, `eqntide://` routes to the new Program Files executable, and saved settings in `%APPDATA%\eqntide\EqnTide\config\` remain intact

### Requirement: De-elevated relaunch and silent `/RESTART` handoff in Windows NSIS
The Windows NSIS installer SHALL support an explicit `/RESTART` command-line switch for silent updates, SHALL leave the Finish page **"Launch EqnTide now"** option unchecked by default, and SHALL launch `eqntide-desktop.exe` at normal (non-Administrator) user integrity when the user explicitly selects the Finish page launch option or invokes `/RESTART`, without launching the desktop GUI during silent `/S` installs that omit `/RESTART`.

#### Scenario: Interactive finish defaults to not launching desktop GUI
- **WHEN** a user completes interactive installation and clicks **Finish** without changing the **"Launch EqnTide now"** option
- **THEN** the option is unchecked by default and the installer exits without launching `eqntide-desktop.exe`

#### Scenario: Interactive finish launches desktop non-elevated when explicitly selected
- **WHEN** a user explicitly checks **"Launch EqnTide now"** on the Finish page and clicks **Finish**
- **THEN** the installer launches `$INSTDIR\eqntide-desktop.exe` as a non-elevated user process

#### Scenario: Silent install with `/S /RESTART` relaunches desktop non-elevated
- **WHEN** `eqntide-<version>-windows-x64-setup.exe` is invoked with `/S /RESTART`
- **THEN** installation completes silently and relaunches `$INSTDIR\eqntide-desktop.exe` as a non-elevated user process

#### Scenario: Silent install with `/S` alone does not launch desktop GUI
- **WHEN** `eqntide-<version>-windows-x64-setup.exe` is invoked with `/S` without `/RESTART`
- **THEN** installation completes silently without opening `eqntide-desktop.exe`

### Requirement: Release publication emits and validates `SHA256SUMS.txt`
The release publication workflow and `scripts/packaging/check_release.py` SHALL generate, validate, and publish a `SHA256SUMS.txt` checksum manifest covering all four native release assets (`.tar.gz`, `.deb`, `.rpm`, and `-setup.exe`) in standard `<64-hex>  <filename>` format alongside every GitHub Release.

#### Scenario: Release workflow attaches verified `SHA256SUMS.txt` with all native assets
- **WHEN** `.github/workflows/release.yml` publishes a tagged release
- **THEN** `SHA256SUMS.txt` is generated with SHA-256 digests for the `.tar.gz`, `.deb`, `.rpm`, and `-setup.exe` assets, validated by `scripts/packaging/check_release.py --artifacts dist`, and uploaded as a release asset

#### Scenario: Missing or mismatched `SHA256SUMS.txt` fails release validation
- **WHEN** `scripts/packaging/check_release.py --artifacts dist` runs against artifacts whose `SHA256SUMS.txt` is missing, malformed, incomplete, or has a digest mismatch
- **THEN** validation fails with a non-zero exit code before GitHub Release publication

### Requirement: Portable Linux glibc baseline build
Official Linux `x86_64` distribution binaries (`eqntide-cli` and `eqntide-desktop`) SHALL be compiled inside a reproducible container environment targeting a glibc `2.34` baseline (AlmaLinux 9) shared by both local packaging and GitHub CI, rather than linking against floating host runner or developer workstation glibc versions.

#### Scenario: Local Fedora build produces glibc 2.34-compatible Linux binaries
- **WHEN** a developer on Fedora (glibc > 2.34) runs the portable Linux build helper using `podman`
- **THEN** `eqntide-cli` and `eqntide-desktop` are compiled inside the AlmaLinux 9 container with no ELF symbol version requirement exceeding `GLIBC_2.34`

#### Scenario: GitHub CI build produces glibc 2.34-compatible Linux binaries independent of host runner OS
- **WHEN** `.github/workflows/build-native.yml` builds the `x86_64-unknown-linux-gnu` native package on `ubuntu-latest`
- **THEN** compilation executes inside the same pinned AlmaLinux 9 container baseline and emits binaries whose maximum required glibc version is at most `GLIBC_2.34`

### Requirement: Mandatory Linux ELF ABI ceiling and dependency gate during packaging
Before staging Linux `.tar.gz`, `.deb`, or `.rpm` packages, `scripts/packaging/package_native.py` SHALL inspect both `eqntide-cli` and `eqntide-desktop` ELF headers and version requirements, and SHALL fail packaging if any `GLIBC_*` version requirement exceeds `2.34` or if `DT_NEEDED` includes unapproved shared libraries. Packaging SHALL support an explicit opt-in `--allow-host-glibc` flag only for local developer-only testing.

#### Scenario: Host-linked binary exceeding GLIBC_2.34 is rejected before packaging
- **WHEN** `scripts/packaging/package_native.py` runs on Linux binaries requiring `GLIBC_2.43` or `GLIBC_2.44` without `--allow-host-glibc`
- **THEN** packaging exits non-zero before emitting `.tar.gz`, `.deb`, or `.rpm` assets and reports the offending binary, offending `GLIBC_*` versions, and the portable build command

#### Scenario: Unexpected dynamic library dependency fails the ABI gate
- **WHEN** `eqntide-cli` links a library outside `{libc.so.6, libm.so.6, libgcc_s.so.1}` or `eqntide-desktop` links a library outside `{libc.so.6, libm.so.6, libgcc_s.so.1, libfreetype.so.6, libfontconfig.so.1}`
- **THEN** packaging exits non-zero and identifies the unexpected `DT_NEEDED` entry

#### Scenario: Explicit developer opt-in bypasses the glibc ceiling check
- **WHEN** `scripts/packaging/package_native.py` is invoked with `--allow-host-glibc` on a host-compiled binary
- **THEN** the glibc ceiling failure is downgraded to a warning so local same-machine smoke packaging remains possible

### Requirement: Accurate minimum glibc metadata in Linux DEB packages
Linux `.deb` packages generated by `scripts/packaging/package_native.py` SHALL declare `libc6 (>= 2.34)` in `DEBIAN/control` matching the portable build baseline, while retaining all existing unified asset filenames (`eqntide-<version>-linux-x64.{tar.gz,deb,rpm}`) and upgrade metadata.

#### Scenario: Generated DEB control file declares versioned libc6 floor
- **WHEN** `scripts/packaging/package_native.py` builds `eqntide-<version>-linux-x64.deb`
- **THEN** `DEBIAN/control` declares `libc6 (>= 2.34)` in `Depends` and preserves existing `Conflicts`/`Replaces`/`Provides` metadata and asset naming

### Requirement: Cross-distro Linux package smoke test in CI
The native packaging workflow `.github/workflows/build-native.yml` SHALL verify the packaged `eqntide-<version>-linux-x64.deb` inside target distribution containers representing both older LTS (`ubuntu:22.04`, glibc 2.35) and Debian 13 / LMDE 7 (`debian:trixie`, glibc 2.41) environments by installing the `.deb` and executing both `eqntide-cli --version` and `eqntide-desktop --version` before uploading artifacts.

#### Scenario: Packaged DEB installs and executes on Ubuntu 22.04 and Debian 13 (LMDE 7) containers
- **WHEN** `.github/workflows/build-native.yml` completes Linux packaging
- **THEN** both `ubuntu:22.04` and `debian:trixie` smoke containers install the generated `.deb` without dependency errors and verify that `/usr/bin/eqntide-cli --version` and `/usr/bin/eqntide-desktop --version` exit `0` with the expected workspace version

### Requirement: Supported native distribution targets are exclusively Windows and Linux
Automated PR CI (`.github/workflows/ci.yml`), native packaging (`.github/workflows/build-native.yml`), tagged releases (`.github/workflows/release.yml`), and `scripts/packaging/package_native.py` SHALL target only Windows (`x64`) and Linux (`x64`), and SHALL NOT define any macOS workflow or accept `*-apple-darwin` packaging targets.

#### Scenario: PR CI, native packaging, and tagged releases exclude macOS runners and workflows
- **WHEN** a pull request targets `main`, native packaging runs, or a `v*` tag triggers `.github/workflows/release.yml`
- **THEN** no workflow under `.github/workflows/` schedules a `macos-*` job
- **AND** `release.yml` validates and publishes only the four Windows and Linux assets plus `SHA256SUMS.txt`

#### Scenario: Packaging script rejects macOS targets before staging
- **WHEN** `scripts/packaging/package_native.py` is invoked with any `*-apple-darwin` target (such as `aarch64-apple-darwin` or `x86_64-apple-darwin`)
- **THEN** the script exits non-zero with an unsupported-platform error before staging any files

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
