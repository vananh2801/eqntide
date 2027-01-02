---
name: eqntide-release
description: Prepare EqnTide releases and Windows/Linux packages, including Word, PowerPoint, WPS Writer, and WPS Presentation add-ins. Use for version bumps, stable/beta/rc builds, local packaging, and release tagging or publishing.
---

# EqnTide Release & Packaging

Follow this workflow whenever preparing a stable release, a pre-release (`beta`/`rc`), a version bump, or local distribution packages.

Start with `git status --short` and `git diff`; preserve existing user changes. Read `README.md`, `scripts/packaging/package_native.py`, `.github/workflows/build-native.yml`, and `.github/workflows/release.yml` as the current packaging contract. Official targets are Windows x64 and Linux x64 only.

## Distribution Contents & Host Boundaries

Every package stages both native binaries (`eqntide-cli`, `eqntide-desktop`) and all four add-ins, including the Windows-only VBA artifacts in Linux archives:

| Host | Repository payload | Installation contract |
| --- | --- | --- |
| Microsoft Word (Windows) | `addins/word/EqnTide.dotm` | Word `STARTUP` under `%APPDATA%\Microsoft\Word\` |
| Microsoft PowerPoint (Windows) | `addins/powerpoint/EqnTide.ppam` | `%APPDATA%\Microsoft\AddIns\EqnTide.ppam`; `Path` and `AutoLoad = 1` (`REG_DWORD`) under `HKCU\Software\Microsoft\Office\<ver>\PowerPoint\AddIns\EqnTide` |
| WPS Writer (Windows/Linux) | `addins/wps-docs/` | `EqnTide`, host type `wps`, URL `EqnTide_1.0.0/` |
| WPS Presentation / Slides (Windows/Linux) | `addins/wps-slides/` | `EqnTideSlides`, host type `wpp`, URL `EqnTideSlides_1.0.0/` |

The WPS `1.0.0` registration paths are installer identifiers, independent of the Cargo release version. Do not replace them during a version bump. Both `publish.xml` and `authaddin.json` must retain the correct `wps`/`wpp` registrations and unrelated add-ins.

All hosts use the local bridge at `http://127.0.0.1:17890`. PowerPoint and WPS Slides support MathType-compatible EMF pictures (WPS can fall back to PNG), with embedded equation data and shape metadata for editing. Native OMML insertion/editing is disabled in presentation sessions; do not claim OMML slide support in release notes.

## 1. Channel & Tag Rules (Never Edit Workflow YAML Per Release)

`.github/workflows/release.yml` automatically controls GitHub Release visibility from the pushed tag name via `prerelease: ${{ contains(github.ref_name, '-') }}`:

- **Stable release (`vX.Y.Z`, no hyphen):** Sets `prerelease: false`, updates GitHub's `/releases/latest`, and makes the release visible to `eqntide-desktop`'s **About -> Check for updates**.
- **Pre-release (`vX.Y.Z-beta.1`, `vX.Y.Z-rc.1`, contains `-`):** Automatically sets `prerelease: true`, keeping it off `/releases/latest`.

Never create a special release branch or toggle `prerelease` manually in `.github/workflows/release.yml`.

## 2. Synchronize Crate Versions (`X.Y.Z` Only)

Before packaging or tagging, verify or bump the single clean `X.Y.Z` version in root `Cargo.toml` under `[workspace.package].version`. All five members inherit it with `version.workspace = true`; explicit member overrides are rejected even when they match.

`scripts/packaging/workspace_version.py` enumerates all members using locked, offline `cargo metadata --no-deps`, validates their raw inheritance declarations and resolved versions, and supplies packaging/release checks. Cargo must be available before validation; this query does not build or update the lockfile. The CLI and desktop compile the inherited version into `CARGO_PKG_VERSION`.

- Never put `-beta.1` into any `Cargo.toml`: `scripts/packaging/package_native.py` (`validate_versions`) rejects mismatched manifests or non-`X.Y.Z` versions, `rpmbuild` rejects `-` in `Version:`, `.deb` sorts hyphenated pre-releases higher than `X.Y.Z`, and `crates/eqntide/src/version.rs` derives the full runtime label from the clean base and build tag.
- For a beta tag like `vX.Y.Z-beta.1`, keep Cargo versions at clean `X.Y.Z` and put `-beta.1` only on the Git tag. The packager resolves the release label from `EQNTIDE_BUILD_TAG`, then `GITHUB_REF_NAME`, then an exact tag on `HEAD`. A matching prerelease tag produces `X.Y.Z-beta.1` filenames/directories, DEB version `X.Y.Z~beta.1`, and RPM `Version: X.Y.Z`, `Release: 0.beta.1`. A mismatched tag falls back to the clean crate version, so check the resolved label explicitly.
- Update `Cargo.lock` if workspace versions changed (`cargo check --workspace` updates lockfile workspace entries cleanly).
- After bumping `[workspace.package].version`, run `python3 scripts/packaging/clean_build.py` to prune stale previous-version workspace artifacts and incremental caches from `target/` without wiping compiled third-party crates (add `--all` to also clear cross-target outputs, `target/doc`, and `target/test_exports`, or `--dist-keep 2` to prune old local `dist/` folders).
- Keep version examples in `README.md` aligned when bumping. Use the version/channel already authorized by the user; ask only if the intended new version or channel cannot be inferred from the request and existing changes.

## 3. Update `CHANGELOG.md` (Required for Every Release)

Every release **must** include an updated `CHANGELOG.md` entry in the release commit — including hotfixes/patches (`vX.Y.Z+1`), minor updates (`vX.Y+1.0`), major updates (`vX+1.0.0`), and pre-releases (`vX.Y.Z-beta.N`, `vX.Y.Z-rc.N`). Follow the existing Keep a Changelog format (`## [<version>] - YYYY-MM-DD` with `Added`, `Changed`, `Fixed`, etc. subsections as applicable).

Always compare against the right baseline tag:

- **Pre-release (`vX.Y.Z-<suffix>`):** Compare against the **immediately preceding release tag** (whether stable or pre-release — e.g., `v1.15.0-beta.2` vs `v1.15.0-beta.1`, or `v1.15.0-beta.1` vs `v1.14.0`).
- **Stable release (`vX.Y.Z`, whether hotfix/patch, minor, or major):** Compare against the **immediately preceding stable release tag** (the latest prior `vA.B.C` tag without a hyphen), rolling up any interim pre-releases so stable-to-stable upgrades see the complete set of changes.

Collect candidate changes from Git history before writing the entry:

```bash
git tag --sort=-v:refname
git log <previous-tag>..HEAD --oneline
```

Summarize user-visible changes accurately from that range, and preserve the host boundary above: never claim native OMML slide support in PowerPoint or WPS Slides.

`.github/workflows/release.yml` automatically extracts the matching `## [<label>]` section (`## [1.15.0]` for stable, `## [1.15.0-beta.1]` for pre-release) via `scripts/packaging/check_release.py --write-release-notes dist/RELEASE_NOTES.md` and publishes it as the GitHub Release page body (`body_path`). The published notes add a direct link to the GitHub-generated source ZIP for the matching tag after the extracted section. The heading label in `CHANGELOG.md` **must** match the release label (`X.Y.Z` for stable or `X.Y.Z-<suffix>` for pre-release) and contain a non-empty body, or `check_release.py` will fail the release workflow.

## 4. Rebuild Word & PowerPoint Artifacts

Run builders from the repository root before release validation and packaging. Both use the shared Python dependencies under `addins/shared/` (Python 3.11+ is needed by the packager's `tomllib`; CI uses Python 3.12):

```bash
python3 -m pip install -r addins/shared/test-requirements.txt
python3 addins/word/build_dotm.py
python3 addins/powerpoint/build_ppam.py
```

Rebuild the corresponding artifact after changes to its `.bas`, builder, shared VBA helpers, or embedded Ribbon/icons. Use a full build when VBA changes; `--ui-only` does not refresh compiled-in VBA source. Review generated binary changes and include required `.dotm`/`.ppam` updates in the release commit.

`scripts/packaging/package_native.py` copies the existing `.dotm` and `.ppam`; it builds neither. `.github/workflows/build-native.yml` rebuilds both artifacts and runs the Python add-in/packaging tests before building native packages on Windows and Linux. Local packaging still requires the rebuild steps above; CI's separate test job also checks the committed artifacts against repository sources.

## 5. Pre-Flight Verification Gate

Follow `.agents/skills/eqntide-precommit/SKILL.md` for code review. Run these checks before committing a release bump or tagging, after rebuilding the VBA artifacts:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo deny --all-features --workspace --locked check advisories licenses bans sources
python3 scripts/packaging/check_release.py
# Or validate a specific upcoming release tag and preview its GitHub Release notes:
# EQNTIDE_BUILD_TAG=vX.Y.Z python3 scripts/packaging/check_release.py --write-release-notes /tmp/eqntide-notes.md
python3 scripts/assets/render_icons.py --check
python3 -m py_compile scripts/packaging/build_linux_portable.py scripts/packaging/package_native.py scripts/packaging/check_release.py scripts/install/configure_wps.py scripts/install/install-session-addins.py addins/word/build_dotm.py addins/powerpoint/build_ppam.py
python3 -m unittest discover -s tests/python -p "test_*.py"
node scripts/checks/check_addin_scripts.js
npm ci --prefix tests/wps
npm test --prefix tests/wps
```

Do not skip WPS regression tests because `node_modules` is absent; install the locked test dependencies first. `npm test --prefix tests/wps` covers Writer insertion/caret/Ribbon behavior and Slides regressions (`test_wps_slides.js`). Python discovery includes Word DOTM and PowerPoint PPAM XML/Ribbon/VBA source checks, icon synchronization, release tag/asset checks, and packaging/install/uninstall tests for both WPS hosts. These are structural or mocked tests, not proof of Office runtime behavior.

`tests/run_all.sh --quick` (Bash) and `.\tests\run_all.bat --quick` (Windows) are convenient Rust/Python/WPS regression runners, but do not replace the format, Clippy, rustdoc, dependency-policy, or artifact-rebuild gates above. Validate changed workflow YAML and, on Windows, parse `scripts/install/*.ps1` with the PowerShell parser as CI does. Report failures and unavailable platform checks explicitly.

## 6. Local Distribution Packaging

Always build the full `--workspace` (root `Cargo.toml` sets `default-members = ["apps/cli"]` so omitting `--workspace` skips `eqntide-desktop`):

### Linux (`dist/linux/<version>/`)

Everyday development (`cargo run`, `cargo test`, `cargo clippy`) stays host-native. For distributable Linux packages, compile inside the pinned AlmaLinux 9 (`glibc 2.34`) builder container first so `eqntide-cli` and `eqntide-desktop` pass the `GLIBC <= 2.34` ELF ABI gate enforced by `package_native.py`:

```bash
python3 scripts/packaging/build_linux_portable.py
python3 scripts/packaging/package_native.py --target x86_64-unknown-linux-gnu --format all
```

`build_linux_portable.py` auto-detects `podman` (Fedora) or `docker` (Ubuntu/Debian/CI) and outputs `target/x86_64-unknown-linux-gnu/release/eqntide-{cli,desktop}`. Pass `--allow-host-glibc` to `package_native.py` only for same-machine local smoke packages; never use it for release artifacts.

Emits `eqntide-<version>-linux-x64.tar.gz`, `eqntide-<version>-linux-x64.deb`, and `eqntide-<version>-linux-x64.rpm`.

`--format all` needs `dpkg-deb` and `rpmbuild` (CI installs `rpm`). Use `--format portable` when only an archive is requested, and report any unbuilt formats.

### Windows (`dist/windows/<version>/`)

```powershell
cargo build --workspace --release --locked --target x86_64-pc-windows-msvc
python scripts/packaging/package_native.py --target x86_64-pc-windows-msvc
$version = python scripts/packaging/package_native.py --print-version
makensis "/DPACKAGE_DIR=$((Resolve-Path "dist/windows/$version").Path)" scripts/packaging/installer.nsi
```

Verify Windows Setup output keeps the `-setup.exe` suffix (`eqntide-<version>-windows-x64-setup.exe`), which `apps/desktop/src/update/check.rs` selects for Windows browser download handoff.

For prerelease previews before creating a tag, set `EQNTIDE_BUILD_TAG` to the intended matching tag for both packaging and `--print-version` (shell environment on Linux, `$env:EQNTIDE_BUILD_TAG` in PowerShell). Remove the override when switching back to stable packaging. Check that neither this variable nor `GITHUB_REF_NAME` selects an unintended label. Windows packaging emits `windows-stage/` and `installer-config.nsh`; NSIS then creates the Setup executable.

### Corresponding Source

Use GitHub’s built-in source downloads. Confirm that the notes and installed README link to the release tag ZIP and untagged CI packages link to the build commit ZIP. From a fresh extraction, set `EQNTIDE_BUILD_TAG` to the full tag, run `cargo fetch --locked`, then `cargo build --release --workspace --frozen`. Compare both binaries and the package label. Keep source and locked dependencies accessible for as long as their binaries are available.

### Package & Host Smoke Checks

- Run the built CLI and desktop with `--version`; verify the full release label including any prerelease suffix. Inspect the archive/staging tree for both binaries, both WPS directories (including `main.js`, `index.html`, `ribbon.xml`, and icons), both VBA artifacts, and the install/uninstall helpers. Check the native and add-in GPL grants, license history in `NOTICE`, dependency, font and icon notices and the matching source URL. Confirm all four add-ins carry the full GPL and Tabler notice and the build-only `excel_press.py` retains its upstream MIT header.
- On Windows, the NSIS installer requests administrator UAC elevation and installs 64-bit machine-wide under `C:\Program Files\EqnTide` (`$PROGRAMFILES64\EqnTide`), writing 64-bit `HKLM` URI/Uninstall/`Run\EqnTideSession` entries and All Users shortcuts, while `install-session-addins.ps1` (via `launch-session-setup.vbs`) configures per-user Word/PowerPoint/WPS add-ins and per-user bridge startup on login. Close Word, PowerPoint, and WPS before install/upgrade/uninstall. Check Word `STARTUP`, PowerPoint PPAM placement and `Path`/`AutoLoad` registration, both WPS registrations, `HKLM` URI handling, legacy `%LOCALAPPDATA%\Programs\EqnTide` retirement (preserving `%APPDATA%\eqntide\EqnTide\config\`), per-user bridge startup, Finish-page non-elevated launch, and `/S` vs `/S /RESTART` behavior. Uninstall should remove `HKLM` keys, All Users shortcuts, `$INSTDIR`, and managed add-ins/PowerPoint keys while preserving unrelated add-ins.
- On Linux, check portable `scripts/install-addin.sh` and DEB/RPM session setup for both WPS hosts, including `wps` and `wps_intl` profile locations and the per-user bridge service. Use a disposable profile or VM for installation checks.
- Where hosts are available, check Ribbon loading and insert -> edit -> save/return in Word, PowerPoint, WPS Writer, and WPS Slides. For presentation hosts verify picture output remains editable, and OMML stays disabled. Record hosts/platforms that were not exercised.

## 7. Tagging & Publish Safety

Before creating or pushing a release tag:

1. Confirm `CHANGELOG.md` is updated for the target release (against the required baseline tag above) and `git status --short` is clean — all version bumps, `CHANGELOG.md` updates, rebuilt artifacts, and doc updates must be committed before creating or pushing a release tag.
2. Confirm `python3 scripts/packaging/package_native.py --print-version` returns the expected `X.Y.Z` (or `X.Y.Z-<suffix>` when checking out a matching tag).
3. Ensure the exact tag and its resulting stable/prerelease mode are authorized. An earlier explicit request to publish that tag is sufficient; local packaging alone does not authorize tagging or pushing. If authorization is missing, finish the reviewable release preparation before asking.
4. Check that the tag's `X.Y.Z` matches all five manifests. Pushing `v*` triggers `release.yml`, which calls the reusable `ci.yml` (Rust, documentation, Python, WPS, dependency policy, then `build-native.yml`) before publishing. Manual dispatch runs the same checks but publishes only when the ref is a tag. `scripts/packaging/check_release.py` rejects malformed/mismatched tags, conflicting packaging labels, and missing or empty `CHANGELOG.md` sections for the tag label; `--artifacts dist` also requires four nonempty native downloads and four validated entries in the separate `SHA256SUMS.txt` before publication, and `--write-release-notes dist/RELEASE_NOTES.md` populates the GitHub Release body. The local pre-flight gate remains required before pushing.
5. After an authorized publish, verify the workflow completed, the Linux portable/DEB/RPM, Windows `-setup.exe` and `SHA256SUMS.txt` are attached, all four digests verify, the notes link to the matching GitHub source ZIP, and GitHub reports the intended release mode. Report the tag, release URL, checks, and any untested hosts; do not report a successful release while the workflow is pending or failed.
