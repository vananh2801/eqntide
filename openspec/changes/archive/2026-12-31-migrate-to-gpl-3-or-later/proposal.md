# Proposal

## Why

MIT allows distributors to keep changes to EqnTide private when shipping modified binaries or add-ins. The project wants recipients of new releases to have access to the corresponding source needed to study, modify, and rebuild both the native applications and EqnTide's own Office and WPS add-ins under `GPL-3.0-or-later`, while keeping earlier MIT grants and third-party notices intact.

## What Changes

- **BREAKING** for downstream redistribution of new versions. Adopt `GPL-3.0-or-later` for the five Rust workspace packages, the native distributions, and EqnTide's own Word, PowerPoint, and WPS add-ins (VBA, JavaScript, shared helpers, and build scripts). Existing MIT releases retain their original terms (native code through `v1.17.5` and add-ins through the original `v1.18.0` build).
- Define contribution terms in `CONTRIBUTING.md`, document previous MIT grants in `NOTICE`, `README.md`, `addins/LICENSE`, and `CHANGELOG.md` without shipping separate legacy `LICENSE-MIT` files, and preserve third-party licenses for reused code (including MIT-licensed `addins/shared/excel_press.py`), vendored patches, fonts, and icons.
- Show the applicable terms offline in About, installer contents (`LICENSE`, `NOTICE`, `THIRD-PARTY.txt`), add-in packages (`LICENSE.txt`), DEB copyright, and RPM license metadata. Keep the existing third-party dependency allowlist in `deny.toml`.
- Provide Corresponding Source through GitHub's built-in tag and commit source archives (`.zip` / `.tar.gz`), linking the exact source archive in generated release notes and packaged documentation while keeping the four native release assets and four-entry `SHA256SUMS.txt`.
- Document how to rebuild exact stable, beta, or RC versions outside Git using `EQNTIDE_BUILD_TAG`, `cargo fetch --locked`, and `vendor/` local patches, and validate channel version labels via `scripts/packaging/build_native.py`. Align the README and `.agents/skills/eqntide-release/SKILL.md` with the final licensing and release contract.

## Capabilities

### New Capabilities

- `project-licensing` covers component terms for native packages and first-party add-ins, preserved third-party and historical notices, Corresponding Source access, and checks that prevent license drift.

### Modified Capabilities

- `release-packaging` adds non-Git source-rebuild label verification and exact source-download links in generated release notes and packaged documentation while preserving the four native release assets, four-entry `SHA256SUMS.txt`, and supported platforms.

## Impact

The change affects Cargo metadata, license files (`LICENSE`, `addins/LICENSE`, embedded `LICENSE.txt` in add-ins), `NOTICE`, `CONTRIBUTING.md`, `CHANGELOG.md`, `README.md`, `.agents/skills/eqntide-release/SKILL.md`, the desktop About view and tests, dependency checks, packaging/validation scripts, NSIS install/uninstall cleanup, and GitHub Actions. It changes redistribution terms for downstream users of EqnTide's Rust packages and first-party add-ins. The bridge protocol, conversion behavior, user documents, and installer selection stay unchanged. Version selection, tagging, and publication are separate release work.
