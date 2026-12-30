# Design

## Context

All five manifests inherit the root license. About interpolates `CARGO_PKG_LICENSE` into localized text, but two layout test files expect `MIT License`. The common package stage copies `LICENSE` and `NOTICE`. NSIS explicitly lists files for installation and removal, and the RPM spec declares MIT. The release validator requires an exact four-file checksum set. See the proposal for the redistribution goal.

## Goals / Non-Goals

**Goals**

Make component terms discoverable from a checkout and an installed copy. Make the source download verifiably match both native builds, including prereleases.

**Non-Goals**

Preserve historical tags, archived OpenSpec changes, user document licensing, bridge APIs, target platforms, dependency selection and the MIT-clean TikZ vocabulary and macro rules. No new version, live release or license exception for proprietary linking.

## Decisions

### Define a default and preserve narrower grants

Put the unmodified GNU GPLv3 text in `LICENSE`. State the explicit version 3 or later grant in `NOTICE`, README, contributor guidance and workspace metadata. The license text alone leaves the version choice unclear. Keep the existing MIT text and copyright in `LICENSE-MIT` and identify the last MIT revision and first GPL revision in the migration record. Use the first release label when assigned. Preserve the original MIT terms for inherited material, including external contributions. The pre-change grant remains available for earlier copies.

Use `addins/LICENSE` for EqnTide's MIT-licensed VBA, JavaScript, shared helpers and add-in build scripts. Explain that generated templates and WPS bundles carry these notices and their included assets retain their own terms. Include notices with independently copied add-ins as well as the native packages. Retain upstream headers, vendor licenses, Tabler MIT and font OFL texts. Review reused code, embedded assets, generated files and linked dependency notices against actual contents. Keep the project default for other new first-party files unless explicitly marked. A repository-wide replacement of every MIT reference would erase valid grants.

Create `CONTRIBUTING.md` with separate terms for native and add-in contributions, including changes that touch both. Link it from the README. Update the README build, release and credits sections, the migration entry in `CHANGELOG.md` and the release checklist in `.agents/skills/eqntide-release/SKILL.md`. Check the active project declarations in context so historical entries and valid MIT credits remain intact. Preserve the Tabler copyright and license path in both README and `NOTICE`.

Record the Office and WPS interfaces and shared code in the review. The local HTTP boundary helps describe the implementation. It cannot by itself settle whether components form a combined work. Resolve any incompatible material before shipping. See [Open Source Guides on changing licenses](https://opensource.guide/legal/#what-if-i-want-to-change-the-license-of-my-project) and [GNU GPLv3 sections 1, 5, 6 and 14](https://opensource.org/license/gpl-3.0).

### Check product metadata separately from dependency policy

Use `license.workspace = true` throughout and validate resolved member metadata. Scope cargo-deny exceptions to the five workspace packages. A global GPL allowance would admit unrelated crates. Use the workspace member IDs to identify local packages. Inspect the full locked Cargo dependency graph in CI for external namesakes. A metadata query with `--no-deps` only verifies the workspace members. Keep existing targets, the dwrote exception and advisory policy intact.

Reuse the localized About label and test its longer value and wrapping. Provide access to the copyright, redistribution and warranty notices and license text offline. Stage these documents centrally, include them in NSIS install and cleanup, document the DEB under `/usr/share/doc/eqntide/` and derive the RPM license expression from the shipped components. Preserve separate font and icon notices.

### Publish a dedicated source archive

Use the download approach in GPLv3 section 6(d). Build `dist/source/<release>/eqntide-<release>-source.tar.xz` from the same checked-out commit as both native jobs. A plain GitHub snapshot omits registry crate sources. The desktop updater accepts a generic `.tar.gz` fallback, so a source archive using that suffix could be selected when the portable asset is absent.

Stage tracked release inputs in a temporary directory. Include source, Cargo manifests and lockfile, both local patches under `vendor/`, assets and generation inputs, add-ins, build and installation scripts, license texts and build instructions. Vendor the locked registry dependencies into a distinct directory using `cargo vendor --locked`. Merge the generated source configuration with the existing Windows Rust flags. Record the commit, full release label and build prerequisites. Exclude local files, credentials, caches and build outputs. Validate the extracted tree with locked offline Cargo resolution and native build checks. Keep general-purpose tools and system prerequisites documented separately.

Generate the archive once per CI run for the selected commit and release label. Make it available with matching access and retention before native uploads. Reuse that archive for the tagged release. A single commit can have several tags, so the commit alone cannot identify a release.

### Rebuild prereleases outside a checkout

An extracted archive lacks Git tags. With both tag environment variables absent, `crates/eqntide/build.rs` and `scripts/packaging/workspace_version.py` fall back to the clean Cargo version. Include the validated tag and commit in the archive and generate copyable shell and PowerShell instructions that set `EQNTIDE_BUILD_TAG` to the full tag, including the leading `v`, for both compilation and packaging. Use the existing override supported by both resolvers. Keep the ordinary untagged checkout fallback and manifest versions unchanged.

Run the documented steps in a clean directory outside any Git checkout with inherited CI tag variables cleared. Compare the rebuilt CLI and desktop version output and `package_native.py --print-version` with the expected label from the original release job. Reject a mismatch before publication, including a beta or RC silently rebuilt as stable.

### Keep checksums and release notes consistent

Extend `check_release.py` and the explicit uploads in `release.yml` together. The current writer ignores a fifth file and the validator rejects its checksum as unexpected. Require exactly five digest entries, one per download. Upload the manifest separately. Keep the existing validation of release tags and native filenames.

Keep changelog section extraction unchanged. When writing release notes, append a single link to `releases/download/v<release>/eqntide-<release>-source.tar.xz` under the project repository URL. Use the same versioned destination in packaged documentation for tagged builds. Point untagged CI recipients to the matching run artifact. Test the complete rendered body independently of the extracted changelog text so a wrong suffix or duplicate link is visible.

## Risks / Trade-offs

- **Incomplete notices or unclear ownership** → Compare Git history, original licenses and release contents. Record unresolved items and resolve them before migration.
- **Larger downloads and longer CI runs** → Publish a single optional source download for both platforms and reuse the locked dependency cache for generation. Keep installer downloads independent.
- **Correct checksum for the wrong revision** → Check embedded revision and release label against the build inputs before generating checksums. Test missing dependencies and mismatched prereleases.
- **Downstream migration costs** → Flag the changed redistribution terms in the changelog and explain the previous MIT boundary to integrators.

## Migration Plan

1. Inventory rights and notices, then introduce the grant, metadata and checks together.
2. Stage packages and source for stable and prerelease fixtures. Verify installation contents, source builds, updates and release validation without publishing.
3. Announce the boundary in the first affected release. Preserve old tags, binaries and notices.
4. Before distribution, revert the staged migration together if validation fails. After distribution, retain matching source and correct defects in a follow-up release. Review rights to subsequent contributions before considering a return to MIT.
