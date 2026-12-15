# desktop-update-check Specification

## Purpose

Provides on-demand stable update checking inside the desktop About view by querying GitHub Releases, comparing SemVer versions, and installing verified platform updates or opening the release page in the browser.

## Requirements

### Requirement: On-demand update check triggered only from About
The desktop application SHALL check for updates only when the user explicitly clicks the **Check for updates** control in the **About** tab, and SHALL NOT perform automatic update checks at startup, on tab navigation, or via modal popups.

#### Scenario: Startup and tab navigation remain offline
- **WHEN** the user launches the desktop application or switches between **Editor**, **Batch DOCX**, **Settings**, and **About** without clicking **Check for updates**
- **THEN** the application MUST NOT initiate any outbound network request to GitHub

#### Scenario: Clicking Check for updates runs asynchronously without blocking UI
- **WHEN** the user clicks **Check for updates** in the **About** tab
- **THEN** the application starts the check on a background thread, transitions the About update status to a checking state, disables duplicate triggers while in flight, and keeps the GUI responsive

### Requirement: Stable-only GitHub Release evaluation and SemVer comparison
The update checker SHALL query the repository's latest stable GitHub Release (`https://api.github.com/repos/vananh2801/eqntide/releases/latest`), reject draft, prerelease, or pre-release-suffixed remote tags (`X.Y.Z-...`), and compare the remote stable `(major, minor, patch)` version against the running application version including any pre-release qualifier.

#### Scenario: Newer stable release is detected
- **WHEN** GitHub returns a non-draft, non-prerelease tag such as `v0.12.0` whose `(major, minor, patch)` version is strictly greater than the running version
- **THEN** the About view reports an available update with the remote version tag

#### Scenario: Running version matches or exceeds latest stable release
- **WHEN** the running application is a stable build and GitHub returns a stable tag equal to or older than the running `(major, minor, patch)` version
- **THEN** the About view reports that the installed version is up to date

#### Scenario: Stable release matching a running pre-release is detected as an update
- **WHEN** the running application is a pre-release build such as `0.12.0-beta.1` and GitHub returns the non-draft, non-prerelease stable tag `v0.12.0`
- **THEN** the About view reports `v0.12.0` as an available update

#### Scenario: Running pre-release version exceeds latest stable release
- **WHEN** the running application is a pre-release build such as `0.12.0-beta.1` and GitHub returns an older stable tag such as `v0.11.0`
- **THEN** the About view reports that the installed version is up to date

#### Scenario: Prerelease or malformed release tags are not offered as updates
- **WHEN** a release payload is marked `draft` or `prerelease`, or has a non-stable or unparseable tag (e.g. `v0.12.0-rc.1`)
- **THEN** the update checker MUST NOT treat it as an available stable update

### Requirement: Inline About feedback and safe browser download link
The **About** tab SHALL display update check and self-update results inline (`Checking`, `Up to date`, `Update available`, `Downloading`, `Verifying`, `Installing`, or `Error`), provide **Update & Restart** for eligible releases alongside a validated `https://` GitHub **Release notes** link, and fall back to opening a validated `https://` GitHub release or installer URL in the user's system browser when in-app updating is unavailable.

#### Scenario: Windows update action prefers the NSIS Setup installer asset
- **WHEN** an update is available on Windows and the release payload includes an HTTPS asset URL ending in `-setup.exe` under `https://github.com/`
- **THEN** an eligible installation offers **Update & Restart** using that installer (with `SHA256SUMS.txt` verification), and browser fallback opens that installer URL (or the validated release `html_url` if no matching setup asset exists)

#### Scenario: Linux update action opens the release page
- **WHEN** an update is available on Linux and in-app self-update is unavailable (such as a dev build, missing `pkexec`, or missing `SHA256SUMS.txt`/matching asset)
- **THEN** clicking the update action opens the validated release `html_url` on GitHub so the user can choose `.deb`, `.rpm`, or `.tar.gz`, while eligible `.deb`, `.rpm`, or portable `.tar.gz` installations offer **Update & Restart** for their matching verified asset

#### Scenario: Untrusted or non-HTTPS URLs are rejected
- **WHEN** a release payload contains a `html_url` or asset `browser_download_url` that does not start with `https://github.com/`
- **THEN** the application MUST ignore that URL rather than passing it to the downloader or system URL handler

#### Scenario: Network, HTTP, or rate-limit errors fail gracefully inline
- **WHEN** the GitHub check or download request fails due to offline state, timeout, non-2xx HTTP status (including 403/429 rate limit), or invalid JSON
- **THEN** the About view displays a concise inline error message and allows the user to retry or open GitHub Releases without crashing or showing a modal dialog

### Requirement: Stable GitHub Release workflow publication
The release publication workflow SHALL publish clean `vX.Y.Z` tags as stable GitHub Releases (`prerelease: false`) so GitHub's `/releases/latest` endpoint resolves newly published stable releases, while marking hyphenated pre-release tags containing `-` (e.g. `v0.12.0-beta.1`) as `prerelease: true`.

#### Scenario: Stable tag is discoverable via latest-release endpoint
- **WHEN** `.github/workflows/release.yml` publishes a clean stable tag without `-` (e.g. `v0.12.0`)
- **THEN** `prerelease` evaluates to `false`, making the release visible to `/repos/vananh2801/eqntide/releases/latest`

#### Scenario: Pre-release tag stays marked as prerelease
- **WHEN** `.github/workflows/release.yml` publishes a tag containing `-` (e.g. `v0.12.0-beta.1`)
- **THEN** `prerelease` evaluates to `true`, preventing the pre-release from overwriting `/repos/vananh2801/eqntide/releases/latest`

### Requirement: Build-time pre-release version identity in About and CLI
When the desktop application is built from a tagged pre-release matching its crate `X.Y.Z` version (such as `v0.12.0-beta.1`), the application SHALL display the full pre-release version string (e.g. `0.12.0-beta.1`) in the **About** header, **About** up-to-date status text, and `--version` output while keeping crate manifests at clean `X.Y.Z`.

#### Scenario: Pre-release tag build displays the pre-release suffix
- **WHEN** `eqntide-desktop` is built for release tag `v0.12.0-beta.1` with crate version `0.12.0`
- **THEN** the **About** view header shows `EqnTide 0.12.0-beta.1`, the up-to-date message references `EqnTide 0.12.0-beta.1`, and `eqntide-desktop --version` prints `eqntide-desktop 0.12.0-beta.1`

#### Scenario: Untyped or mismatched tag falls back to crate version
- **WHEN** `eqntide-desktop` is built without a matching release tag or when a tag's `X.Y.Z` base does not match the crate version
- **THEN** the application displays the clean crate `X.Y.Z` version without failing the build

### Requirement: About external links dispatch to an active system browser handler
The **About** tab SHALL wire its external browser actions—including the **GitHub** repository hyperlink, **Open release** / **Download**, **Release notes**, and **Open Releases**—to an enabled platform URL handler so clicking any validated link invokes the user's system browser across all desktop renderer backends.

#### Scenario: Clicking the About GitHub repository link opens the repository page
- **WHEN** the user clicks the **GitHub** repository hyperlink in the **About** tab
- **THEN** the desktop application dispatches the repository URL to the enabled platform URL handler so the system browser opens the repository page

#### Scenario: Clicking an About release or error action opens the validated URL in the browser
- **WHEN** the user clicks **Open release**, **Download**, **Release notes**, or **Open Releases** in the **About** tab with a trusted GitHub URL
- **THEN** the desktop application both emits the URL command and routes it through an active system browser integration rather than dropping it as a disabled-feature no-op

### Requirement: In-app update download with progress, cancellation, and SHA-256 verification
When a newer stable release includes a matching platform installer/archive and a trusted `SHA256SUMS.txt` manifest, the desktop application SHALL allow the user to trigger an in-app download on a background thread showing inline progress and a **Cancel** control, enforcing HTTPS and a strict GitHub asset redirect host allowlist, writing atomically under `<data_local_dir>/updates/`, and verifying the SHA-256 digest before executing any installer.

#### Scenario: Downloading update streams progress and verifies SHA-256 before install
- **WHEN** the user clicks **Update & Restart** for an eligible release
- **THEN** the desktop application downloads `SHA256SUMS.txt` and the matching platform asset over HTTPS (allowing redirects only to trusted GitHub asset hosts), displays download progress inline, and proceeds to installation only after the computed SHA-256 matches `SHA256SUMS.txt`

#### Scenario: SHA-256 mismatch aborts installation and removes the staged file
- **WHEN** the downloaded installer or archive does not match its expected digest in `SHA256SUMS.txt`
- **THEN** the application deletes the downloaded file, MUST NOT execute it, and displays an inline verification error with retry and browser fallback options

#### Scenario: Untrusted redirect host is rejected during download
- **WHEN** a download request redirects to a non-HTTPS URL or a host outside the trusted GitHub asset allowlist
- **THEN** the downloader aborts immediately without saving or executing the response and displays an inline error

#### Scenario: Cancelling a download stops transfer and cleans up temporary files
- **WHEN** the user clicks **Cancel** while an update is downloading
- **THEN** the background transfer stops promptly, partial temporary files are removed, and the About view returns to the `Available` state

### Requirement: Cross-platform automatic installation and restart handoff
After SHA-256 verification, the desktop application SHALL install the matching Windows NSIS, Linux DEB/RPM, Linux portable, or macOS bundle update and release its single-instance lock before restart or handoff. Development builds and unsupported installations SHALL fall back to the release page.

#### Scenario: Windows installation invokes silent NSIS with `/RESTART` and exits cleanly
- **WHEN** SHA-256 verification passes on a Windows installation
- **THEN** the desktop application invokes the verified `-setup.exe` with `/S /RESTART /D=<current_install_dir>` (triggering UAC), releases its single-instance lock, and exits once elevation succeeds so the installer replaces files and relaunches the desktop app non-elevated

#### Scenario: Linux DEB and RPM installations elevate via pkexec and restart cleanly
- **WHEN** SHA-256 verification passes on a Linux `.deb` or `.rpm` system package installation
- **THEN** the desktop application installs the package via `pkexec` (`apt-get -o APT::Sandbox::User=root install -y` / `dpkg -i` for DEB; `rpm -U --replacepkgs --nosignature` for RPM), releases its single-instance lock upon exit code `0`, spawns the updated `/usr/bin/eqntide-desktop`, and exits

#### Scenario: Linux portable `.tar.gz` extracts safely, refreshes add-ins, and restarts
- **WHEN** SHA-256 verification passes on a user-writable Linux portable installation
- **THEN** the desktop application validates all archive entries against path traversal and escaping symlinks, atomically updates the portable directory, refreshes WPS add-ins and user bridge service when configured, releases its single-instance lock, spawns the updated binary, and exits

#### Scenario: macOS updates preserve optional installations
- **WHEN** a writable macOS app bundle receives a verified archive for its running architecture
- **THEN** the updater validates the bundle, replaces its contents with rollback on replacement failure, refreshes only existing WPS add-ins and a configured launch agent, and restarts the updated desktop

#### Scenario: No matching Unix update
- **WHEN** a macOS installation is incomplete or unwritable, or a portable Linux or macOS update lacks its matching archive
- **THEN** the desktop offers the release page and never installs an archive for another platform

#### Scenario: Cancelling UAC or Polkit elevation keeps the application running
- **WHEN** the user cancels the Windows UAC prompt or Linux Polkit (`pkexec`) password dialog during installation
- **THEN** the desktop application remains open, transitions back to the `Available` state with a concise cancellation notice, and allows retrying

#### Scenario: Dev builds or releases without `SHA256SUMS.txt` fall back to browser link
- **WHEN** the app runs from a Cargo `target/` build directory, lacks `pkexec` on a system Linux install, or the remote release omits `SHA256SUMS.txt` or a matching platform asset
- **THEN** the About view offers the existing **Open release** browser button instead of attempting self-modification

### Requirement: Active session guard and update cache cleanup
Before restarting to apply an update, the desktop application SHALL warn and require explicit confirmation if an Office editing session is active or an unsaved equation draft exists, and SHALL clean up stale downloaded files in `<data_local_dir>/updates/` on startup.

#### Scenario: Active Office session or unsaved draft prompts confirmation before updating
- **WHEN** the user clicks **Update & Restart** while an Office session is active or the canvas/LaTeX draft has unsaved edits
- **THEN** the About view displays an inline warning requiring explicit confirmation before downloading/restarting

#### Scenario: Stale downloaded installers are cleaned on next launch
- **WHEN** the desktop application starts up and `<data_local_dir>/updates/` contains files left over from a prior update
- **THEN** the application removes those stale files best-effort without affecting startup or user settings

### Requirement: Windows elevated update launch resolves verified PowerShell path
When launching elevated NSIS self-updates on Windows via `-Verb RunAs`, the desktop updater SHALL resolve PowerShell exclusively from the verified absolute `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe` path and SHALL refuse to search `PATH` or the current working directory if `SystemRoot` is missing, relative, or does not contain the executable.

#### Scenario: Valid absolute SystemRoot resolves Windows PowerShell executable
- **WHEN** `SystemRoot` is an absolute path containing `System32\WindowsPowerShell\v1.0\powershell.exe`
- **THEN** the Windows updater invokes that verified absolute executable path with `-EncodedCommand` and `CREATE_NO_WINDOW`

#### Scenario: Missing or relative SystemRoot aborts elevation without PATH fallback
- **WHEN** `SystemRoot` is unset, relative, or lacks `System32\WindowsPowerShell\v1.0\powershell.exe`
- **THEN** the Windows updater returns an error without invoking bare `powershell.exe` from `PATH` or the current working directory
