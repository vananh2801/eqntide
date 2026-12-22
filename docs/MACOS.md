# EqnTide on Apple Silicon

Automated macOS CI and GitHub Release `.pkg` publishing are currently paused until a real-device Apple Silicon tester is available. Maintainers can still generate an experimental ARM64 candidate on demand with the manual `.github/workflows/macos-candidate.yml` workflow or build locally on an Apple Silicon Mac. Intel and Universal packages and Microsoft Office integration are outside this build. The deployment target is macOS 11.0. Native installation and the supported WPS edition still need confirmation on a tester's Mac. The package contains both WPS clients. Profile setup is experimental. Neither WPS distribution has passed real-device acceptance yet.

## Install a candidate

While automated macOS CI and GitHub Release `.pkg` publishing are paused, maintainers can run `.github/workflows/macos-candidate.yml` from GitHub Actions using `workflow_dispatch`. It uses a single Apple Silicon runner to build and smoke-test `eqntide-<version>-macos-arm64.pkg`, prints its `shasum -a 256` digest in the workflow log, uploads the `.pkg` as a workflow artifact, and does not publish to GitHub Releases. Download the candidate and compare its digest against the same trusted workflow run, or build locally as described below.

1. Obtain `eqntide-<version>-macos-arm64.pkg` and its expected SHA-256 from the trusted manual workflow run or local build. In Terminal, change to the download directory and run `shasum -a 256 ./eqntide-<version>-macos-arm64.pkg` with the actual filename. Compare the entire digest with the matching line. Stop on a mismatch or unknown origin.
2. Close EqnTide and WPS. Open the package in Finder. The package is unsigned, application code is signed ad hoc and there is no Apple notarization. The checksum detects changed bytes but does not identify the publisher.
3. If macOS cannot identify the developer, review [Apple's guidance](https://support.apple.com/en-us/102445). Only for a verified download you trust, use **System Settings → Privacy & Security → Open Anyway** if offered after trying to open the file. Respect managed-device restrictions. Stop on malware or damage alerts. Leave Gatekeeper enabled.
4. Confirm installation in Installer. Administrator approval may be required. Open **Applications → EqnTide** once. The app can start its own local bridge. A per-login agent starts the bundled CLI in server mode on later graphical logins. Use `/usr/local/bin/eqntide-cli --version` to check the installed CLI.

## WPS Writer and Presentation

Start WPS once to create its profile, quit WPS completely, then start EqnTide. Desktop and the login bridge check the two candidate profile roots below. A missing profile is skipped and checked on the next startup. Each existing profile receives physical `EqnTide_1.0.0` and `EqnTideSlides_1.0.0` folders inside `jsaddons`. This replaces the matching versioned links used by the earlier fork. The link targets are left alone.

- `~/Library/Containers/com.kingsoft.wpsoffice.mac/Data/Library/Application Support/Kingsoft/wps`
- `~/Library/Application Support/Kingsoft/wps`

If installation was blocked, quit WPS and retry as the logged-in user. An explicit repair enables both add-ins. Startup respects an existing disabled flag in authaddin.json. If the profile is inaccessible or malformed, inspect the reported profile before retrying. The standalone editor remains available.

```sh
/usr/local/bin/eqntide-cli --wps repair
```

### Diagnose a grey Ribbon or missing Batch icon

1. With WPS fully closed, run `/usr/local/bin/eqntide-cli --wps probe`. Open Writer and Presentation separately. In **EqnTide Test**, press **Test click**. The expected alert is **EqnTide: WPS Ribbon callback OK**. This test uses no bridge, token, image or document operations.
2. If the test button is grey too, check the WPS add-in manager, selected profile and host permissions. If only the real controls are grey, check JavaScript initialization. When a console is available, record the EqnTide events **load**, **ready**, **enabled**, **image** and **click**. No document data is needed.
3. If **image btnBatchConverter** appears but the icon is a question mark, check that `batch.png` is next to `main.js` inside the registered folder. A missing callback points to a different issue than an unreadable file.
4. Fully quit WPS and run `/usr/local/bin/eqntide-cli --wps remove-probe` to remove the test tabs. To remove all managed registrations before uninstall, use `/usr/local/bin/eqntide-cli --wps remove`. Normal startup will register the main clients again if EqnTide is still installed.

## Updates and recovery

Use **About → Check for updates**. Stable releases are checked by default. Enable **Include prerelease updates** below the check controls to also receive newer prereleases; this choice is saved across restarts. Only versions strictly newer by SemVer qualify, including prerelease-to-stable updates of the same core version. Changing the checkbox does not check automatically. Save work and close WPS before choosing **Download & Open Installer**. The app checks the package against SHA256SUMS.txt and quits after handing it to Installer. Complete the prompts yourself, reopen EqnTide and check About. Cancelling before installation leaves the old version available. Use **Open release** if the installed path, package or manifest is unavailable.

For removal, close the editor and WPS and sign out other sessions. Run the following as the logged-in user. The script verifies the package receipt, bundle, login agent and CLI link, then requests administrator approval for machine-wide removal. It preserves user settings and documents.

```sh
/bin/sh /Applications/EqnTide.app/Contents/Resources/uninstall-macos.sh
```

If the ownership checks fail, inspect the conflicting installation before proceeding. To roll back, remove the current package and install a previously verified candidate if available.

## Build on a native Mac

Local builds on an Apple Silicon Mac remain available while automated macOS CI and GitHub Release `.pkg` publishing are paused. Use ARM64 Rust stable, Xcode Command Line Tools and Python 3.12. Run from the repository root. For an on-demand candidate, maintainers can trigger `.github/workflows/macos-candidate.yml` with `workflow_dispatch`; it uses a single Apple Silicon runner and does not publish to GitHub Releases. No Apple account or certificate is needed.

```sh
test "$(uname -m)" = arm64
export MACOSX_DEPLOYMENT_TARGET=11.0
rustup target add aarch64-apple-darwin
cargo build --workspace --release --locked --target aarch64-apple-darwin
python3 scripts/packaging/package_native.py --target aarch64-apple-darwin
version=$(python3 scripts/packaging/package_native.py --print-version)
shasum -a 256 "dist/macos/$version/eqntide-$version-macos-arm64.pkg"
```

Before tagging, run the candidate through the checklist below. Keep the release tag channel independent of the Mac experimental label. Record the lowest OS actually tested separately from the deployment target.

## Tester checklist

Use disposable documents. Record **pass**, **fail** or **blocked** for each check with the EqnTide version, Mac chip, macOS version, WPS version and download source. Report only redacted messages and reproduction steps. Do not send tokens, personal paths, whole configuration files or private documents.

- [ ] Download via browser, check the digest and record the actual Gatekeeper prompts. Verify the Applications icon and both executable versions.
- [ ] Without WPS, edit `\\frac{α}{\\sqrt{x}}` and a matrix. Check glyphs at two zoom levels, Command+C/V with TextEdit and Command+Z. Check default rendering and launch with `--software` after quitting.
- [ ] Convert the same sample DOCX in Batch and CLI. Check editable output and unchanged source. Developers can run `python3 scripts/checks/check_native_conversion.py /usr/local/bin/eqntide-cli /Applications/EqnTide.app/Contents/MacOS/eqntide-desktop`.
- [ ] Log out and back in. Check `curl -fsS http://127.0.0.1:17890/health` and confirm no unsolicited window. Test with login startup disabled. A conflicting listener should produce an error without being killed.
- [ ] Run `open 'eqntide://open'` with the app closed and again with it minimized. Expect one focused window. Try `open 'eqntide://open?tab=batch'` and confirm the Batch tab. Unsupported actions must not change documents.
- [ ] Launch Writer and Presentation once. Run `/bin/sh /Applications/EqnTide.app/Contents/Resources/probe_macos_wps.sh`. Record the edition, distribution source and any redacted candidate directory names. The probe only lists metadata and file presence. Missing results do not establish that WPS lacks add-in support.
- [ ] For each host, confirm JavaScript add-in loading and access to the loopback bridge before accepting automatic registration. Record which registration files the host recognizes. Keep blocked checks open.
- [ ] **Writer** — Confirm one ribbon, insert a formula, save, reopen, edit and toggle LaTeX twice. Launch Batch and check surrounding text.
- [ ] **Presentation** — Repeat on an equation picture. Confirm editability after reopening, PNG fallback where applicable and preservation of native OMML, links and slide count.
- [ ] Repeat with WPS installed after EqnTide and after an upgrade. Check unrelated add-ins and test cold start with the agent disabled.
- [ ] With two controlled versions, cancel a download, retry, then cancel Installer. Reopen the original version. Complete the next upgrade and verify preferences, CLI, both ribbons and one bridge.
- [ ] Remove the app. Check that the CLI link and login agent are gone, the next login starts no EqnTide service, and unrelated add-ins, preferences and documents remain intact.
