# repo-governance-and-release Specification

## Purpose

Defines CI supply-chain security, workspace dependency policy, project licensing, and native release packaging.

## Requirements

### Requirement: Workflow actions are pinned to full commit SHAs
Every external `uses:` reference across `.github/workflows/*.yml` (excluding local `./.github/workflows/...` reusable workflows) SHALL specify an immutable 40-character hexadecimal Git commit SHA rather than a mutable branch or version tag.

#### Scenario: Workflow audit verifies immutable commit SHAs across CI, build, and release workflows
- **WHEN** repository workflow checks inspect `.github/workflows/ci.yml`, `.github/workflows/build-native.yml`, and `.github/workflows/release.yml`
- **THEN** every external GitHub Action reference MUST use a 40-character lowercase hex commit SHA (optionally followed by a `# vX.Y.Z` version comment)

#### Scenario: Privileged release action cannot follow a retargeted tag
- **WHEN** `.github/workflows/release.yml` executes the `publish` job with `contents: write` permission
- **THEN** `actions/checkout`, `actions/setup-python`, `dtolnay/rust-toolchain`, `actions/download-artifact`, and `softprops/action-gh-release` MUST all resolve to pinned commit SHAs

### Requirement: Downloaded CI tools verify repository-pinned digests and explicit versions
Any external binary archive downloaded directly inside a workflow `run:` step SHALL be verified against a hardcoded SHA-256 digest committed in the repository before extraction or execution, and fallback package-manager tool installs in packaging jobs SHALL specify an explicit version.

#### Scenario: Downloaded actionlint archive is verified against an inline SHA-256 digest
- **WHEN** the `workflow-lint` job downloads `actionlint` in `.github/workflows/ci.yml`
- **THEN** the step MUST verify the archive against a committed SHA-256 digest in `.github/workflows/ci.yml` without relying on a remotely fetched checksum file

#### Scenario: Fallback Windows NSIS installation pins an explicit package version
- **WHEN** `build-native.yml` installs NSIS via Chocolatey because `makensis.exe` is absent on the Windows runner
- **THEN** the command MUST pass an explicit `--version` argument rather than installing an unpinned floating package

### Requirement: Container images used in packaging and CI are pinned to immutable digests
Every container base image (`FROM`) in repository packaging Containerfiles and every container image reference invoked in `.github/workflows/*.yml` SHALL specify an immutable `@sha256:<64-hex>` digest rather than a mutable tag alone, and any external installer binary downloaded inside a packaging Containerfile SHALL be verified against a committed SHA-256 digest before execution.

#### Scenario: Packaging Containerfile pins base image digest and verifies downloaded rustup-init
- **WHEN** repository security tests inspect `scripts/packaging/linux-build.Containerfile`
- **THEN** the `FROM` instruction references an immutable `@sha256:<64-hex>` digest and any downloaded `rustup-init` binary is verified against an inline committed SHA-256 digest before execution

#### Scenario: CI cross-distro smoke containers pin immutable image digests
- **WHEN** repository security tests inspect `.github/workflows/build-native.yml`
- **THEN** every `ubuntu:22.04` and `debian:trixie` container image reference includes an immutable `@sha256:<64-hex>` digest

### Requirement: Native and first-party add-in license and migration boundary
EqnTide SHALL declare `GPL-3.0-or-later` for the native project, all five Rust workspace packages, and EqnTide's own Office and WPS add-ins from the migration onward. The project SHALL preserve historical MIT grant boundaries in its documentation and notices and identify contribution terms clearly in `CONTRIBUTING.md`.

#### Scenario: A downstream developer inspects the new release
- **WHEN** the developer checks `LICENSE`, `addins/LICENSE`, `NOTICE`, `README.md`, and Cargo metadata
- **THEN** the full GPLv3 text and explicit version 3 or later grant are available, and `eqntide`, `eqntide-editor`, `eqntide-bridge`, `eqntide-cli`, and `eqntide-desktop` all inherit `GPL-3.0-or-later`

#### Scenario: An integrator compares old and new terms
- **WHEN** an integrator reads `CHANGELOG.md`, `NOTICE`, `addins/LICENSE`, and `CONTRIBUTING.md` via `README.md`
- **THEN** they can identify the previous MIT grant boundaries (native code through `v1.17.5` and add-ins through the original `v1.18.0` build), the continuing rights for earlier releases, and the `GPL-3.0-or-later` terms for new contributions across Rust crates and first-party add-ins

#### Scenario: A contributor submits native or add-in changes
- **WHEN** a contributor reads `CONTRIBUTING.md` before submitting code to Rust crates, Office VBA, WPS JavaScript, shared helpers, or add-in build scripts
- **THEN** the guidance identifies `GPL-3.0-or-later` for original EqnTide code and requires preserving upstream licenses and notices for reused code, vendored patches, fonts, and icons

### Requirement: Add-in packages and upstream grants remain identifiable
EqnTide SHALL apply `GPL-3.0-or-later` to its own Word, PowerPoint, WPS Writer, and WPS Presentation add-in code, including shared helpers and build scripts, while preserving MIT on `addins/shared/excel_press.py` and preserving applicable third-party licenses and copyright notices across source and binary distributions.

#### Scenario: An add-in is copied or installed independently
- **WHEN** a recipient obtains `addins/word/EqnTide.dotm`, `addins/powerpoint/EqnTide.ppam`, or a WPS Writer/Presentation add-in bundle through a supported installation path
- **THEN** a combined `LICENSE.txt` containing `addins/LICENSE`, the full GPLv3 `LICENSE`, and the Tabler Icons MIT license accompanies the template archive or WPS bundle

#### Scenario: A recipient checks bundled materials
- **WHEN** a recipient inspects the repository sources or installed files
- **THEN** `NOTICE` and staged files identify applicable upstream grants, including MIT for `addins/shared/excel_press.py` and Tabler Icons, OFL 1.1 for bundled fonts, and preserved licenses for local patches under `vendor/`

#### Scenario: Tabler attribution survives the project license change
- **WHEN** `README.md`, `NOTICE`, and staged icons are inspected
- **THEN** both documents retain the Tabler author, copyright, MIT license, and `assets/icons/sources/tabler/LICENSE.txt` path, and `icons/tabler-LICENSE.txt` matches the upstream license text

### Requirement: Product licensing does not relax dependency checks
CI SHALL validate the inherited license of each workspace member and preserve the existing third-party license policy across Linux and Windows.

#### Scenario: Product packages use the new license
- **WHEN** both target graphs contain the five correctly licensed workspace packages
- **THEN** the license audit accepts those packages without a global GPL allowance

#### Scenario: License drift is rejected
- **WHEN** a member overrides the workspace license or an external dependency relies solely on a GPL allowance reserved for the workspace
- **THEN** the check fails and identifies the offending package

#### Scenario: An external package shares a workspace name
- **WHEN** a registry package has the same name as a workspace member and requires the workspace-only GPL exception
- **THEN** CI rejects the external package and reports its identity while continuing to accept the local member

### Requirement: Installed license information
Every native distribution SHALL provide the applicable terms offline and identify the native license consistently in package metadata and the localized desktop About view.

#### Scenario: A user checks a native installation
- **WHEN** a user opens About on Windows or Linux at the supported minimum window size in any supported locale
- **THEN** the full `GPL-3.0-or-later` identifier is readable and the user can read the copyright, redistribution terms, warranty disclaimer, and license text offline

#### Scenario: A maintainer inspects package contents
- **WHEN** the maintainer examines the installed NSIS, portable, DEB, or RPM payload
- **THEN** `LICENSE`, `NOTICE`, and `THIRD-PARTY.txt` are present beside the executables (and `/usr/share/doc/eqntide/copyright` in DEB), package metadata reflects the shipped components (`GPL-3.0-or-later AND MIT AND OFL-1.1` in RPM), and NSIS cleans up any legacy `LICENSE-MIT` left by the original `v1.18.0` build

### Requirement: Corresponding Source access
EqnTide SHALL offer matching Corresponding Source alongside downloadable native builds via GitHub's tag and commit source archives at no additional charge for as long as those builds remain available. The repository source SHALL include preferred editable forms, local dependency patches under `vendor/`, `Cargo.lock`, build inputs, installation scripts, and rebuild instructions for both targets.

#### Scenario: Recipient rebuilds a stable or prerelease download
- **WHEN** a recipient downloads the matching GitHub source ZIP or tar.gz archive, runs `cargo fetch --locked`, sets `EQNTIDE_BUILD_TAG` to the full tag, and builds with `cargo build --release --workspace --frozen`
- **THEN** the compiled CLI, desktop binary, and `package_native.py --print-version` report the matching release label while `Cargo.toml` stays at clean `X.Y.Z`

#### Scenario: Untagged CI packages link to the exact build commit
- **WHEN** a CI build stages packages from an untagged commit
- **THEN** the packaged `README.md` links to that repository commit's GitHub source ZIP (`/archive/<GITHUB_SHA>.zip`)

#### Scenario: Missing or tampered license notices block packaging
- **WHEN** a staged package or embedded add-in archive is missing `LICENSE`, `NOTICE`, `THIRD-PARTY.txt`, `icons/tabler-LICENSE.txt`, or valid add-in `LICENSE.txt` notices
- **THEN** `scripts/packaging/package_native.py` fails before emitting distribution artifacts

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

### Requirement: Cross-platform dependency audit detects newly unmaintained crates
The workspace `cargo-deny` configuration SHALL evaluate `advisories`, `licenses`, `bans`, and `sources` across all workspace members (`eqntide`, `eqntide-editor`, `eqntide-bridge`, `eqntide-cli`, `eqntide-desktop`) and targets (`x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`), SHALL enable `unmaintained` advisory checking rather than disabling it globally, and SHALL restrict any advisory ignores to explicitly documented transitive exceptions.

#### Scenario: Full workspace cargo-deny check passes without suppressing direct unmaintained crates
- **WHEN** `cargo deny --all-features --workspace --locked check advisories licenses bans sources` is executed
- **THEN** the check MUST pass with zero errors, zero direct unmaintained dependencies (`ttf-parser` and `ab_glyph` absent from the workspace graph), and any ignored advisories MUST be limited to documented transitive upstream dependencies

### Requirement: Wildcard dependency specifications are disallowed
Workspace dependency policy SHALL deny wildcard (`*`) version requirements across all manifests via `bans.wildcards = "deny"`.

#### Scenario: Dependency audit enforces non-wildcard versions
- **WHEN** `cargo deny --all-features --workspace --locked check bans` runs against the workspace manifests
- **THEN** all workspace dependencies MUST use explicit version constraints and the `bans` check MUST succeed with zero wildcard errors

### Requirement: Repository checks reject reversed application and library dependencies
The repository dependency check SHALL enforce acyclic normal and build dependencies: `eqntide` is independent of other workspace packages; editor and bridge libraries depend only on `eqntide`; CLI uses the engine and bridge; desktop uses the engine, editor, and bridge. Libraries SHALL NOT depend on application packages.

#### Scenario: The intended five-package graph passes
- **WHEN** the repository dependency check evaluates the declared workspace package graph
- **THEN** it accepts the engine, editor, bridge, CLI, and desktop with only their permitted workspace dependency edges

#### Scenario: An engine-to-bridge or library-to-application edge fails
- **WHEN** a normal or build dependency makes the engine depend on bridge, makes a library depend on CLI or desktop, or introduces any other prohibited workspace edge
- **THEN** the repository dependency check fails and identifies the offending dependency path

### Requirement: Engine and editor dependency checks exclude application adapters
The repository dependency check SHALL reject CLI argument-parser, HTTP-server, and window/UI dependencies in the normal or build dependency closure of `eqntide` and `eqntide-editor`. The check SHALL run in CI and SHALL evaluate target-specific declarations without relying on an installed graphical environment.

#### Scenario: CLI and HTTP dependencies are introduced through an indirect dependency
- **WHEN** the engine or editor acquires `clap`, `tiny_http`, or a window/UI dependency directly or transitively
- **THEN** the repository dependency check fails with the offending dependency path

#### Scenario: A prohibited dependency is declared only for another platform
- **WHEN** an engine or editor normal/build dependency violates the boundary only under a Windows or Linux target condition
- **THEN** the dependency check still reports the violation instead of accepting the graph for the current host alone

#### Scenario: Headless development remains independent of GUI packages
- **WHEN** the engine and editor are checked on a headless development environment
- **THEN** their package build does not compile CLI argument parsing, the HTTP server, or desktop window/UI dependencies

### Requirement: Workspace lints forbid unsafe code across all workspace targets
The root `Cargo.toml` SHALL declare `[workspace.lints.rust]` with `unsafe_code = "forbid"`, and all five workspace members (`eqntide`, `eqntide-editor`, `eqntide-bridge`, `eqntide-cli`, `eqntide-desktop`) SHALL inherit `[lints] workspace = true` alongside `#![forbid(unsafe_code)]` at each crate root so libraries, binaries, `build.rs` scripts, and integration tests all reject `unsafe` code at compile time.

#### Scenario: Workspace compilation enforces unsafe_code forbid beyond crate roots
- **WHEN** the workspace manifests are checked or compiled across libraries, binaries, build scripts, and integration tests
- **THEN** root `Cargo.toml` defines `[workspace.lints.rust]` with `unsafe_code = "forbid"` and every workspace member inherits `[lints] workspace = true`

### Requirement: Vendored Wayland clipboard patch avoids unnecessary unsafe blocks and tolerates lock poisoning
The vendored `vendor/smithay-clipboard` crate SHALL read and write `calloop` pipe sources via safe `&**file` borrows rather than `unsafe { file.get_mut() }`, and SHALL recover from poisoned `file_drag` handler locks instead of panicking inside the clipboard worker thread.

#### Scenario: Calloop clipboard pipe handlers use safe borrows without get_mut
- **WHEN** `vendor/smithay-clipboard/src/state.rs` handles `load_selection` and `send_request` pipe callbacks
- **THEN** both callbacks borrow the underlying `File` safely without calling `unsafe { file.get_mut() }`

#### Scenario: Poisoned file_drag handler lock does not panic the clipboard worker
- **WHEN** `vendor/smithay-clipboard/src/file_drag.rs` registers or emits a drag event after a prior handler panic poisoned the mutex
- **THEN** the lock recovers the inner state instead of panicking and terminating the Wayland clipboard thread
