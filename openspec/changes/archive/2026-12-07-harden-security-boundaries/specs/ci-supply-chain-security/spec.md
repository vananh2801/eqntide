# ci-supply-chain-security Specification

## Purpose

Protects continuous integration, native packaging, and release publication workflows against mutable tag hijacking, unverified tool downloads, and floating package installs.

## ADDED Requirements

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
