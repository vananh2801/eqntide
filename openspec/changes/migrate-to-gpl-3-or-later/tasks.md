# Tasks

## 1. Establish the migration boundary

- [x] 1.1 Record the pre-migration MIT revision and inventory contributions, upstream ports, local patches, linked crates, fonts and icons. Check every shipped component against its license text and resolve gaps before changing the grant.
- [x] 1.2 Document the Word, PowerPoint and WPS interfaces and shared inputs. Verify each generated add-in against its sources and identify all required notices, including embedded assets.
- [x] 1.3 Preserve the original MIT text in `LICENSE-MIT`, install the official GPLv3 text in `LICENSE` and add `addins/LICENSE`. Compare both texts with their originals and verify upstream headers remain intact.
- [x] 1.4 Update `NOTICE`, the README credits and license section and an unreleased `CHANGELOG.md` entry. Check the explicit GPL version choice, migration boundary and upstream links. Verify archived OpenSpec history, vendor grants and MIT-clean TikZ rules remain unchanged.
- [x] 1.5 Create `CONTRIBUTING.md` and link it from the README. Verify a contributor can identify the terms for a native-only change, an add-in-only change and a submission touching both.

## 2. Enforce workspace and desktop metadata

- [x] 2.1 Set the workspace SPDX identifier and add inheritance checks. Verify all five members through `cargo metadata --locked --no-deps --format-version 1` and add a failing override fixture to the workspace tests.
- [x] 2.2 Scope exceptions in `deny.toml` to the product crates and verify package identities in CI. Use full locked dependency metadata to test an unrelated GPL-only dependency and an external namesake. Run `cargo deny --all-features --workspace --locked check advisories licenses bans sources` with the original third-party allowlist.
- [x] 2.3 Cover `LICENSE-MIT`, `CONTRIBUTING.md` and the other affected documentation in CI path filters. Add a check for stale project declarations and test that legitimate MIT attributions still pass.
- [x] 2.4 Update About and its offline notice access. Replace the hardcoded expectations in `about_cases.rs` and `shell_cases.rs`. Test English, Vietnamese and Russian at minimum width for readable license text, correct wrapping and accessible legal notices.
- [x] 2.5 Extend `tests/python/test_native_integration.py` to assert that only the five workspace packages receive GPL exceptions. Verify global GPL permission fails the test and the existing `dwrote` MPL exception remains isolated.

## 3. Carry notices through distribution

- [x] 3.1 Include MIT and asset notices in the generated Office templates and WPS directories. Extend add-in tests to inspect generated and independently installed copies for the notices and working entry points.
- [x] 3.2 Update `package_native.py` staging, DEB documentation and RPM license metadata. Inspect extracted portable, DEB and RPM fixtures for the complete notice inventory and confirm package names and upgrade metadata are unchanged.
- [x] 3.3 Update NSIS file installation and cleanup in `installer.nsi`. Test Windows installation and removal for expected notices and preservation of unrelated files.
- [x] 3.4 Document the installed notice locations and source access in packaged documentation. Check paths and release-specific links against stable and prerelease fixtures.
- [x] 3.5 Extend `test_native_integration.py` to inspect both Windows and Linux staging trees. Confirm the project GPL, original MIT, add-in notices and font OFL files match their sources. Exercise a missing notice as a failure case.
- [x] 3.6 Strengthen `test_package_native_stages_icons_and_license` in `tests/python/test_icons.py`. Compare the staged Tabler license bytes with `assets/icons/sources/tabler/LICENSE.txt`, check copyright and MIT attribution in README and `NOTICE`, and retain the existing icon exclusion assertions.

## 4. Provide Corresponding Source

- [x] 4.1 Generate a versioned source archive from tracked inputs with revision metadata, build instructions, local patches and locked dependency sources. Test inclusion of required inputs and exclusion of untracked files, credentials, build outputs and caches.
- [x] 4.2 Update README build instructions and generate shell and PowerShell steps for the archive. Set `EQNTIDE_BUILD_TAG` from the validated full tag for compilation and packaging. In `tests/python/test_workspace_version.py`, verify `workspace_version.py` resolves stable, beta and RC overrides outside Git and retains the untagged fallback.
- [x] 4.3 Add archive validation against the expected commit and full label. Test missing scripts, missing dependencies, a stale commit and a wrong prerelease suffix. Each case must fail before distribution.
- [ ] 4.4 Test the `crates/eqntide/build.rs` and Python tag paths together on both targets. Start outside Git with an empty Cargo cache and clear inherited tag variables. Follow the archive instructions, preserve platform flags and run `cargo build --release --workspace --frozen`. Compare both applications' versions and `package_native.py --print-version` to the expected stable, beta and RC labels. Confirm a missing prerelease override fails the comparison.
- [x] 4.5 Make matching source available to native CI recipients. Verify the workflow produces one source artifact per run with equal access and retention, and prevents native uploads when source preparation fails.

## 5. Validate release publication and updater behavior

- [x] 5.1 Update `check_release.py` and the independent file list and count assertions in `tests/python/test_release_validation.py`. For both channels, verify five distinct filenames and five matching digests. Reproduce rejection of a valid fifth digest before the fix and acceptance afterward. Reject a missing source line, empty archive, duplicate, extra entry or tampered file.
- [x] 5.2 Keep the exact `extract_release_notes` assertions for changelog text. Update the `--write-release-notes` output assertions in `test_release_validation.py` to check the complete body with one matching source URL for stable, beta and RC tags. Repeat generation and verify no duplicated link or changelog mutation.
- [x] 5.3 Add desktop update tests with the source asset first, with and without a matching native asset. Verify all supported installation modes ignore source downloads and retain existing checksum checks with a five-entry manifest.
- [x] 5.4 Reuse the validated CI archive in `release.yml`. Use workflow tests and actionlint to verify source upload, checksum validation, generated notes and the existing tag-only publication guard. Check that an untagged CI build directs users to its own source artifact.
- [x] 5.5 Update the README release instructions and `.agents/skills/eqntide-release/SKILL.md` including preflight, release notes and post-publication checks. Compare both documents with the validated fixture list of four native downloads, one source archive and a separate checksum manifest.

## 6. Verify the complete migration

- [x] 6.1 Follow the repository release skill for local packaging. Dry-run both release channels without tagging or publishing. Confirm the four unchanged native names, one source archive, five matching checksum entries and valid source directions.
- [x] 6.2 Run the repository precommit skill's formatting, strict Clippy, workspace test and rustdoc checks, the Python and WPS suites and `openspec validate migrate-to-gpl-3-or-later --strict`. Record results and resolve failures before handoff.
