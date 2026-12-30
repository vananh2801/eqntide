# Spec Delta

## Purpose

Define how contributors and recipients identify EqnTide's licensing terms, retain existing permissions and obtain the source matching a native download.

## ADDED Requirements

### Requirement: Native project license and migration boundary
EqnTide SHALL declare `GPL-3.0-or-later` for the native project and all five Rust packages from the migration onward. The project SHALL preserve historical MIT notices and identify which contribution terms apply to each component.

#### Scenario: A downstream developer inspects the new release
- **WHEN** the developer checks the root license, notices, README and Cargo metadata
- **THEN** the full GPLv3 text and explicit version 3 or later grant are available and the engine, editor, bridge, CLI and desktop all inherit that SPDX identifier

#### Scenario: An integrator compares old and new terms
- **WHEN** an integrator reads the migration announcement in `CHANGELOG.md` and follows the README link to `CONTRIBUTING.md`
- **THEN** they can identify the change boundary, the preserved MIT text and copyright, the continuing rights for earlier releases, and the terms for new native and add-in contributions

#### Scenario: A contribution spans both licensing scopes
- **WHEN** a contributor changes a Rust crate and an Office or WPS add-in in one submission
- **THEN** the guidance identifies the GPL-3.0-or-later terms for the native change, the MIT terms for the add-in change and the requirement to preserve applicable upstream notices

### Requirement: Add-in and upstream grants remain identifiable
EqnTide SHALL retain MIT for its Word, PowerPoint, WPS Writer and WPS Presentation add-in code, including shared helpers. It SHALL preserve applicable third-party licenses and copyright notices across source and binary distributions.

#### Scenario: An add-in is copied independently
- **WHEN** a recipient obtains a Word or PowerPoint template or a WPS bundle through a supported installation path
- **THEN** the associated MIT grant, copyright and required notices for included assets accompany the copy

#### Scenario: A recipient checks bundled materials
- **WHEN** a recipient inspects the sources or installed files
- **THEN** the notices identify applicable upstream grants, including MIT for Tabler icons and OFL 1.1 for bundled fonts, and include required license texts for the material distributed

#### Scenario: Tabler attribution survives the project license change
- **WHEN** the README credits, `NOTICE` and staged icons are inspected
- **THEN** both documents retain the Tabler author, copyright, MIT license and source license path, and `icons/tabler-LICENSE.txt` matches the upstream license text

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
Every native distribution SHALL provide the applicable terms offline and identify the native license consistently in package information and the localized desktop About view.

#### Scenario: A user checks a native installation
- **WHEN** a user opens About on Windows or Linux at the supported minimum window size in any supported locale
- **THEN** the full `GPL-3.0-or-later` identifier is readable and the user can locate the copyright, redistribution terms, warranty disclaimer and license text without a network connection

#### Scenario: A maintainer inspects package contents
- **WHEN** the maintainer examines the installed NSIS, portable, DEB or RPM payload
- **THEN** the GPL, retained MIT and applicable third-party notices are present and package metadata accurately reflects the shipped components

### Requirement: Corresponding Source access
EqnTide SHALL offer matching Corresponding Source alongside downloadable native builds at no additional charge for as long as those builds remain available. The source SHALL include the preferred editable forms, required dependency sources, build inputs, installation scripts and instructions for both targets.

#### Scenario: Recipient rebuilds a stable or prerelease download
- **WHEN** a recipient follows the source directions supplied with a release and extracts the archive on a supported build host with documented tools and system prerequisites
- **THEN** the release label and revision match the binaries and the recipient can build the native workspace with the locked dependencies offline

#### Scenario: CI artifacts are available before a release
- **WHEN** a CI run offers native downloads
- **THEN** the same run offers matching source with equivalent access and retention

#### Scenario: Source inputs are incomplete or stale
- **WHEN** the source lacks a required input or identifies a different revision or release label
- **THEN** publication fails with a diagnostic identifying the missing input or mismatch
