# project-licensing Specification

## Purpose

Define how contributors and recipients identify EqnTide's licensing terms, retain historical and upstream permissions, and obtain the Corresponding Source matching a native download.

## Requirements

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
