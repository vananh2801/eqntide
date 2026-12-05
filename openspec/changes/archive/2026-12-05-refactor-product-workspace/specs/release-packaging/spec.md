# Spec Delta

## ADDED Requirements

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
