# Spec Delta

## ADDED Requirements

### Requirement: Manual-only macOS candidate workflow decoupled from PR CI and tagged releases
Automated PR CI (`.github/workflows/ci.yml`), native packaging (`.github/workflows/build-native.yml`), and tagged releases (`.github/workflows/release.yml`) SHALL target only Windows (`x64`) and Linux (`x64`). A separate `.github/workflows/macos-candidate.yml` workflow triggered solely by `workflow_dispatch` SHALL build, verify, and upload `eqntide-<version>-macos-arm64.pkg` as a CI artifact on one Apple Silicon runner without publishing to GitHub Releases.

#### Scenario: PR CI and tagged releases complete without requesting a macOS runner
- **WHEN** a pull request targets `main` or a `v*` tag triggers `.github/workflows/release.yml`
- **THEN** neither `ci.yml` nor `build-native.yml` schedules a `macos-*` job
- **AND** `release.yml` validates and publishes only the four Windows and Linux assets plus `SHA256SUMS.txt`

#### Scenario: Maintainer builds an on-demand macOS candidate package
- **WHEN** a maintainer manually triggers `.github/workflows/macos-candidate.yml` via `workflow_dispatch`
- **THEN** a single Apple Silicon macOS runner verifies architecture, runs Rust/Python/WPS checks, builds and smoke-tests `eqntide-<version>-macos-arm64.pkg`, and uploads it as a CI artifact without modifying any GitHub Release

#### Scenario: Supply-chain pinning applies to the manual macOS workflow
- **WHEN** repository workflow security tests inspect `.github/workflows/*.yml`
- **THEN** every external `uses:` reference in `.github/workflows/macos-candidate.yml` is pinned to a 40-character hexadecimal commit SHA
