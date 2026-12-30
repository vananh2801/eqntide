# Proposal

## Why

MIT allows distributors to keep changes to the EqnTide engine and editor private when shipping modified binaries. The project wants recipients of future native releases to have access to the code needed to study, modify and rebuild those releases, while keeping Office integrations reusable under MIT.

## What Changes

- **BREAKING** for downstream redistribution of new versions. Adopt `GPL-3.0-or-later` for the five Rust packages and the native distribution as a whole. Existing MIT releases retain their original terms.
- Keep the project's Word, PowerPoint and WPS add-in code under MIT. Define contribution terms in `CONTRIBUTING.md`, retain previous MIT grants and preserve third-party notices for code, fonts and icons.
- Show the applicable terms in About, source documentation, installer contents and Linux package metadata. Keep the existing third-party dependency allowlist.
- Offer one versioned Corresponding Source archive with each stable release and prerelease. Validate all five downloads against `SHA256SUMS.txt` and link the matching source in release notes.
- Document how to rebuild the exact stable, beta or RC version without Git metadata. Align the README and maintainer release checklist with the new download set.

## Capabilities

### New Capabilities

- `project-licensing` covers component terms, notices, source access and checks that prevent license drift.

### Modified Capabilities

- `release-packaging` expands the published asset set and checksum manifest to include a platform-independent source archive while preserving native names and supported platforms.

## Impact

The change affects Cargo metadata, license files, contributor guidance, release notes, the repository release skill, the desktop About view and tests, dependency checks, packaging scripts and GitHub Actions. It changes redistribution terms for downstream users of the Rust libraries. The bridge protocol, conversion behavior, user documents and installer selection stay unchanged. Version selection, tagging and publication are separate release work.
