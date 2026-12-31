# Tasks

## 1. Establish the migration boundary

- [x] 1.1 Record the pre-migration MIT revision and inventory contributions, upstream ports, local patches, linked crates, fonts, and icons. Check every shipped component against its license text and resolve gaps before changing the grant.
- [x] 1.2 Document the Word, PowerPoint, and WPS interfaces and shared inputs. Verify each generated add-in against its sources and identify all required notices, including embedded assets.
- [x] 1.3 Install the official GPLv3 text in `LICENSE` and add `addins/LICENSE` (`GPL-3.0-or-later` for EqnTide's own add-in code while preserving MIT on `addins/shared/excel_press.py` and Tabler Icons). Document earlier MIT grants in `NOTICE`, `README.md`, and `addins/LICENSE` without shipping separate legacy `LICENSE-MIT` files.
- [x] 1.4 Update `NOTICE`, the README credits and license section, and the `v1.18.0` `CHANGELOG.md` entry (distinguishing the reissued `v1.18.0` build from the original build). Check the explicit GPL version choice, migration boundary, and upstream links. Verify archived OpenSpec history, vendor grants, and MIT-clean TikZ rules remain unchanged.
- [x] 1.5 Create `CONTRIBUTING.md` and link it from the README, defining `GPL-3.0-or-later` for original native and add-in contributions while requiring upstream notices to remain intact.

## 2. Enforce workspace and desktop metadata

- [x] 2.1 Set the workspace SPDX identifier to `GPL-3.0-or-later` and add inheritance checks. Verify all five members through `cargo metadata --locked --no-deps --format-version 1` and add a failing override fixture to the workspace tests.
- [x] 2.2 Scope exceptions in `deny.toml` to the product crates and verify package identities in CI. Use full locked dependency metadata to test an unrelated GPL-only dependency and an external namesake. Run `cargo deny --all-features --workspace --locked check advisories licenses bans sources` with the original third-party allowlist.
- [x] 2.3 Cover `LICENSE`, `NOTICE`, `CONTRIBUTING.md`, `CHANGELOG.md`, and affected documentation in CI path filters. Verify legitimate MIT attributions and third-party notices remain intact.
- [x] 2.4 Update About and its offline license viewer. Replace the hardcoded expectations in `about_cases.rs` and `shell_cases.rs`. Test English, Vietnamese, and Russian at minimum width for readable license text, correct wrapping, and accessible legal notices.
- [x] 2.5 Extend `tests/python/test_native_integration.py` to assert that only the five workspace packages receive GPL exceptions. Verify global GPL permission fails the test and the existing `dwrote` MPL exception remains isolated.

## 3. Carry notices through distribution

- [x] 3.1 Generate and embed combined `LICENSE.txt` (`addins/LICENSE`, `LICENSE`, and Tabler MIT) in the generated Office templates (`EqnTide.dotm`, `EqnTide.ppam`) and WPS directories (`addins/wps-docs/`, `addins/wps-slides/`). Extend add-in tests to inspect generated and independently installed copies for the notices and working entry points.
- [x] 3.2 Update `package_native.py` staging (`LICENSE`, `NOTICE`, `THIRD-PARTY.txt`, `icons/tabler-LICENSE.txt`, and `verify_notices`), DEB `/usr/share/doc/eqntide/copyright`, and RPM `License: GPL-3.0-or-later AND MIT AND OFL-1.1` metadata. Confirm package names and upgrade metadata are unchanged.
- [x] 3.3 Update NSIS file installation and cleanup in `installer.nsi` (installing `LICENSE`, `NOTICE`, `THIRD-PARTY.txt` and removing any legacy `LICENSE-MIT`). Test Windows installation and removal for expected notices and preservation of unrelated files.
- [x] 3.4 Document the installed notice locations and GitHub source download links in packaged `README.md`. Check paths and release-specific/commit-specific links against tagged and untagged CI fixtures.
- [x] 3.5 Extend `test_native_integration.py` to inspect both Windows and Linux staging trees. Confirm `LICENSE`, `NOTICE`, `THIRD-PARTY.txt`, add-in `LICENSE.txt`, and font OFL files match their sources, and exercise missing/tampered notices as failure cases.
- [x] 3.6 Strengthen `test_package_native_stages_icons_and_license` in `tests/python/test_icons.py`. Compare staged Tabler license bytes with `assets/icons/sources/tabler/LICENSE.txt`, check copyright and MIT attribution in `README.md` and `NOTICE`, and retain the existing icon exclusion assertions.

## 4. Provide Corresponding Source and label verification

- [x] 4.1 Use GitHub's built-in tag and commit source archives with `Cargo.lock` and tracked local patches in `vendor/` instead of building a separate custom source tarball asset.
- [x] 4.2 Update `README.md` rebuild instructions with `cargo fetch --locked`, `EQNTIDE_BUILD_TAG` (Linux shell and PowerShell), and `cargo build --release --workspace --frozen`. Verify `workspace_version.py` resolves stable, beta, and RC overrides outside Git and retains the untagged fallback.
- [x] 4.3 Add `scripts/packaging/build_native.py` and `tests/python/test_build_native.py` to build native binaries from the checked-out revision and verify packager, CLI, and desktop version labels.
- [x] 4.4 Exercise `--check-channels` on manual branch runs in `.github/workflows/build-native.yml` so stable, beta, and RC labels are verified on both Linux and Windows before staging the requested version.
- [x] 4.5 Ensure untagged CI packages prepend the exact commit source link (`/archive/<GITHUB_SHA>.zip`) in staged `README.md`.

## 5. Validate release publication and updater behavior

- [x] 5.1 Keep `check_release.py` and `tests/python/test_release_validation.py` validating the four native downloads (`.tar.gz`, `.deb`, `.rpm`, `-setup.exe`) and four matching digests in `SHA256SUMS.txt`, rejecting missing, empty, duplicate, extra, or tampered entries.
- [x] 5.2 Keep `extract_release_notes` assertions for changelog text and update `--write-release-notes` assertions in `test_release_validation.py` to verify one matching `/archive/refs/tags/v<release>.zip` link for stable, beta, and RC tags without duplicating links or mutating `CHANGELOG.md`.
- [x] 5.3 Verify desktop updater asset selection and `SHA256SUMS.txt` verification continue selecting only matching native installers/archives across supported installation modes.
- [x] 5.4 Keep `.github/workflows/release.yml` publishing the four native downloads plus `SHA256SUMS.txt` and generated release notes with the tag-only publication guard, validated by workflow tests and `actionlint`.
- [x] 5.5 Update `README.md` and `.agents/skills/eqntide-release/SKILL.md` (preflight, Corresponding Source rebuild steps, release notes, and post-publication checks) to match the four native downloads, separate `SHA256SUMS.txt`, and GitHub source downloads.

## 6. Verify the complete migration

- [x] 6.1 Follow `.agents/skills/eqntide-release/SKILL.md` for local packaging and notice checks across stable and prerelease labels, confirming the four native names, four checksum entries, embedded add-in `LICENSE.txt`, and valid source links.
- [x] 6.2 Run the repository precommit checks (`cargo fmt`, strict `clippy`, `cargo test`, `cargo doc`, `cargo deny`, Python and WPS suites) and `openspec validate migrate-to-gpl-3-or-later --strict`.
