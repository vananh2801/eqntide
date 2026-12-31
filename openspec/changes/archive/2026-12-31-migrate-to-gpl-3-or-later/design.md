# Design

## Context

All five manifests inherit the root license. About interpolates `CARGO_PKG_LICENSE` into localized text and lets users read the bundled license offline. The common package stage copies `LICENSE`, `NOTICE`, and generated `THIRD-PARTY.txt`. NSIS explicitly lists files for installation and removal, DEB generates `/usr/share/doc/eqntide/copyright`, and the RPM spec declares the combined shipped licenses. The release validator requires the four native downloads and a four-entry `SHA256SUMS.txt`. See the proposal for the redistribution goal.

## Goals / Non-Goals

**Goals**

Make component terms discoverable from a checkout, an installed copy, and independently installed add-ins. Make Corresponding Source and rebuild instructions verifiably match both native builds, including prereleases.

**Non-Goals**

Preserve historical tags, archived OpenSpec changes, user document licensing, bridge APIs, target platforms, dependency selection, and the MIT-clean TikZ vocabulary and macro rules. No new version bump beyond the release workflow, no separate custom source tarball asset, and no license exception for proprietary linking.

## Decisions

### Define a GPL-3.0-or-later default and preserve historical and upstream grants

Put the unmodified GNU GPLv3 text in `LICENSE`. State the explicit version 3 or later grant in `NOTICE`, `README.md`, `CONTRIBUTING.md`, `addins/LICENSE`, and workspace `Cargo.toml`. The license text alone leaves the version choice unclear. Document the previous MIT boundary directly in `NOTICE`, `README.md`, `addins/LICENSE`, and `CHANGELOG.md` (native code through `v1.17.5`; add-ins through the original `v1.18.0` build at commit `321dfb98c26a5599a6432c6db35534a756c9528c`) instead of shipping separate legacy `LICENSE-MIT` files; have NSIS clean any leftover `LICENSE-MIT` from the original `v1.18.0` install. Preserve the original MIT terms for earlier copies and inherited upstream material.

Use `addins/LICENSE` for EqnTide's `GPL-3.0-or-later` VBA, JavaScript, shared helpers, and add-in build scripts. Keep Brandan's MIT header intact on `addins/shared/excel_press.py`. Generate a combined `LICENSE.txt` (`addins/LICENSE`, full `LICENSE`, and `assets/icons/sources/tabler/LICENSE.txt`) and include it in `addins/wps-docs/`, `addins/wps-slides/`, `addins/word/EqnTide.dotm`, and `addins/powerpoint/EqnTide.ppam` so independently installed add-ins carry full license and asset notices. Retain upstream headers, vendor licenses (`vendor/smithay-clipboard`, `vendor/hdrshot-egui-backend`), Tabler MIT, and font OFL texts. Keep the project default for new first-party files unless explicitly marked.

Create `CONTRIBUTING.md` stating `GPL-3.0-or-later` for contributions across all five Rust packages and EqnTide's Office/WPS add-ins, while requiring upstream licenses and notices to stay intact. Link it from `README.md`. Update the README build, release, and credits sections, the release entry in `CHANGELOG.md`, and the release checklist in `.agents/skills/eqntide-release/SKILL.md`. Preserve the Tabler copyright and license path in both `README.md` and `NOTICE`.

### Check product metadata separately from dependency policy

Use `license.workspace = true` throughout and validate resolved member metadata. Scope `cargo-deny` exceptions in `deny.toml` to the five workspace packages. A global GPL allowance would admit unrelated crates. Use workspace member IDs to identify local packages and inspect the full locked Cargo dependency graph in CI for external namesakes. Keep existing targets, the `dwrote` exception, and advisory policy intact.

Reuse the localized About label and test its longer value, wrapping, and offline license viewer across supported locales. Stage `LICENSE`, `NOTICE`, and `THIRD-PARTY.txt` centrally alongside the executables, include them in NSIS install and cleanup (removing any legacy `LICENSE-MIT`), assemble `/usr/share/doc/eqntide/copyright` in DEB packages, and declare `GPL-3.0-or-later AND MIT AND OFL-1.1` in RPM metadata. Preserve separate font and icon notices.

### Use GitHub source downloads and verify channel labels in CI

Provide Corresponding Source via GitHub's built-in tag source archives (`https://github.com/vananh2801/eqntide/archive/refs/tags/v<release>.zip` and `.tar.gz`) rather than building and uploading a separate fifth tarball asset. Local patches live under `vendor/`, and `Cargo.lock` pins all registry dependencies so recipients run `cargo fetch --locked` before offline builds with `cargo build --release --workspace --frozen`.

Keep `package_native.py` and `check_release.py` validating the four native downloads (`.tar.gz`, `.deb`, `.rpm`, `-setup.exe`) and four-entry `SHA256SUMS.txt`. For untagged CI runs, `package_native.py` links packaged `README.md` to `https://github.com/<repo>/archive/<GITHUB_SHA>.zip`.

### Rebuild prereleases outside a checkout

An extracted GitHub source archive lacks Git tags. With both tag environment variables absent, `crates/eqntide/build.rs` and `scripts/packaging/workspace_version.py` fall back to the clean Cargo version. Document copyable shell and PowerShell steps in `README.md` that set `EQNTIDE_BUILD_TAG` to the full tag (including the leading `v`) for compilation and packaging, then compare both binaries' `--version` output against `python3 scripts/packaging/package_native.py --print-version`.

Add `scripts/packaging/build_native.py` so CI builds from the checked-out revision using `Cargo.lock` and, on manual branch dispatches (`--check-channels`), verifies stable, beta, and RC version labels across the packager, CLI, and desktop binaries before staging the requested version.

### Keep checksums and release notes consistent

Keep `check_release.py` generating and verifying four deterministic digest entries in `SHA256SUMS.txt` matching the four native downloads uploaded by `.github/workflows/release.yml`.

Keep changelog section extraction unchanged. When writing release notes with `--write-release-notes`, append exactly one link to `https://github.com/vananh2801/eqntide/archive/refs/tags/v<release>.zip` if not already present, failing if duplicated. Test the complete rendered body independently of extracted changelog text across stable, beta, and RC tags.

## Risks / Trade-offs

- **Incomplete notices or unclear ownership** → Compare Git history, original licenses, and release contents; verify `LICENSE`, `NOTICE`, `THIRD-PARTY.txt`, `icons/tabler-LICENSE.txt`, and add-in `LICENSE.txt` bytes automatically during staging (`verify_notices`).
- **Missing registry cache in GitHub source downloads** → Document `cargo fetch --locked` followed by `cargo build --release --workspace --frozen` and keep `Cargo.lock` plus `vendor/` local patches tracked in the repository.
- **Wrong prerelease suffix outside Git** → Document `EQNTIDE_BUILD_TAG` explicitly and verify stable, beta, and RC labels in `build_native.py` and `test_workspace_version.py`.
- **Downstream migration clarity** → Document the exact previous MIT boundary (`v1.17.5` for native code, commit `321dfb98c26a5599a6432c6db35534a756c9528c` / original `v1.18.0` for add-ins) in `CHANGELOG.md`, `NOTICE`, `README.md`, and `addins/LICENSE`.

## Migration Plan

1. Inventory rights and notices, then introduce `GPL-3.0-or-later`, metadata, add-in notices, and automated checks together.
2. Stage packages for stable and prerelease fixtures; verify notice inventory, channel version labels, updater compatibility, and release validation without publishing.
3. Announce the boundary in `v1.18.0`, distinguishing the reissued `v1.18.0` build from the original build. Preserve old tags, binaries, and earlier MIT grants.
4. Keep source tags and locked dependencies accessible for as long as binaries remain available.
