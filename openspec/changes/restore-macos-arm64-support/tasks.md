# Tasks

Automated macOS CI and release publication were paused by `pause-macos-ci-and-release` pending a real-device Apple Silicon tester.

## 1. Establish native compatibility

- [ ] 1.1 Restore a native ARM64 job in ci.yml and resolve platform build issues. Verify the host architecture, locked workspace tests and warning-free Clippy on macOS alongside existing jobs.
- [ ] 1.2 Align deployment target and build prerequisites with dependencies. Record the minimum and tested versions in the build guide and verify against Mach-O metadata.
- [ ] 1.3 Probe both WPS hosts on the tester's Mac with the existing JavaScript clients. Record edition, source, profile fixtures, ribbon loading, URI access and loopback results with secrets removed. Flag unsupported hosts before implementing registration.

## 2. Desktop and CLI

- [x] 2.1 Audit renderer startup, math font resolution, Command modifiers and clipboard support. Add regression tests and a Mac checklist for rendered glyphs, external paste and keyboard editing.
- [x] 2.2 Exercise batch conversion and CLI on a shared DOCX fixture without WPS. Verify equivalent converted equations and unchanged source documents.

## 3. Application bundle and installer

- [x] 3.1 Replace blanket Darwin rejection in package_native.py and test_native_integration.py. Test ARM64 staging, Intel and mixed-slice rejection, tag suffixes and existing Linux and Windows outputs.
- [ ] 3.2 Stage Info.plist, icon, binaries and WPS resources. Verify each architecture, ad-hoc signature and final bundle integrity with native tools.
- [ ] 3.3 Generate an unsigned full .pkg with CLI link and login agent payload. Inspect package contents, OS and architecture checks and upgrade ordering. Test refusal to overwrite unrelated files.
- [ ] 3.4 Add build-native.yml candidate packaging and smoke install on an isolated ARM64 runner. Verify both --version outputs and document reproducible local packaging without Apple credentials.

## 4. Session lifecycle

- [ ] 4.1 Wire the login agent and first launch to shared per-user setup. Test repeated starts, disabled startup, private token ownership and port conflicts without killing other users' processes.
- [ ] 4.2 Handle cold and warm eqntide://open events. Verify one focused editor, authenticated bridge access and rejection of unsupported actions.
- [ ] 4.3 Implement upgrade and removal cleanup. Document logout, restart and removal steps and verify no stale owned agent or CLI link remains after uninstall.

## 5. WPS integration

- [x] 5.1 Implement discovery and registration for confirmed Writer and Presentation profiles. Test missing WPS, late installation, malformed files, denied writes and preservation of unrelated add-ins using temporary fixtures.
- [x] 5.2 Refresh both add-ins and credentials per user. Verify duplicate-free repair, rollback on interrupted writes and selective uninstall. Document supported editions and how to retry setup.
- [x] 5.3 Validate both host clients against authenticated bridge fixtures. Cover token refresh, cold start, Writer editing and Presentation picture metadata, PNG fallback and OMML restrictions.
- [ ] 5.4 Export localized Ribbon callbacks (`GetLabel`, `GetScreentip`, and `GetSupertip`) in `scripts/packaging/macos-wps/callbacks.js` to match `ribbon.xml` and `main.js`, and extend `tests/wps/test_macos_payload.js` and `scripts/checks/check_addin_scripts.js` to cover them.
- [ ] 5.5 Include confirmed macOS WPS profile `jsaddons` roots in `crates/eqntide-bridge/src/server/auth.rs` bridge-token synchronization alongside transactional macOS setup, with unit tests covering macOS profile paths.

## 6. Interactive updates

- [x] 6.1 Add installed ARM64 detection and exact stable asset selection. Test prerelease filtering, development builds, wrong architectures, missing manifest and browser fallback.
- [x] 6.2 Connect the About action to the existing downloader and guard. Test progress, cancellation, untrusted redirects, digest mismatch and active drafts with no premature Installer launch.
- [x] 6.3 Open only the verified package in Installer. Test failed launch, retry, staging lifetime and cancellation without reporting false success. Document manual approval and reopening.

## 7. Release validation and user guidance

- [ ] 7.1 Extend check_release.py and release.yml together. Dry-run stable and beta fixtures with all five assets and SHA256SUMS.txt. Verify missing or tampered packages fail and prior platform filenames remain unchanged.
- [ ] 7.2 Document experimental Apple Silicon support in README and docs/MACOS.md, including unsigned installation, checksum verification, per-item approval, managed-device restrictions and rollback. Label only the macOS release asset Experimental. Verify stable and beta labels, unchanged filenames and release notes free of recurring platform notices.
- [x] 7.3 Publish a tester checklist in the repository covering steps below, expected outcomes, OS and WPS versions and redacted error reports. Verify no tokens or private documents are requested.

## 8. Integrated acceptance before publication

- [ ] 8.1 On a tester's Apple Silicon Mac, download the candidate, compare its checksum, record Gatekeeper behavior and verify clean install, CLI, standalone editing, DOCX output, login and URI routing.
- [ ] 8.2 On that Mac, record separate Writer and Presentation results for insert, save, reopen, edit, Toggle LaTeX and batch launch. Verify cold start and preservation of unrelated add-ins. Keep failed or untested hosts open.
- [ ] 8.3 Exercise a controlled two-version update including cancellation and retry on Mac. Confirm the new version, saved preferences, refreshed add-ins, single bridge and clean uninstall.
- [ ] 8.4 Run repository precommit checks, packaging and add-in suites and strict OpenSpec validation. Confirm Windows and Linux CI still pass and record remaining Mac limitations before enabling publication.
