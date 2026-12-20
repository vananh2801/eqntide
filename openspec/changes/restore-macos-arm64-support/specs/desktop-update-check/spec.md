# Spec Delta

## MODIFIED Requirements

### Requirement: Inline About feedback and safe browser download link
The **About** tab SHALL show update status inline (`Checking`, `Up to date`, `Update available`, `Downloading`, `Verifying`, `Installing`, or `Error`), provide **Update & Restart** on eligible Windows and Linux installations or **Download & Open Installer** on eligible Apple Silicon installations alongside a validated `https://` GitHub **Release notes** link, and fall back to opening a validated `https://` GitHub release or installer URL in the user's system browser when in-app updating is unavailable.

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

#### Scenario: Installed Mac selects the exact stable package
- **WHEN** a user checks for updates from an installed Apple Silicon app and a newer stable release contains `eqntide-<version>-macos-arm64.pkg` and its checksum manifest
- **THEN** About offers **Download & Open Installer** and explains that installation requires user approval
- **AND** a development build or release missing the matching package or manifest offers **Open release** instead

### Requirement: In-app update download with progress, cancellation, and SHA-256 verification
When a newer release eligible under the selected prerelease preference includes a matching platform installer/archive and a trusted `SHA256SUMS.txt` manifest, the desktop application SHALL allow the user to trigger an in-app download on a background thread showing inline progress and a **Cancel** control, enforcing HTTPS and a strict GitHub asset redirect host allowlist, writing atomically under `<data_local_dir>/updates/`, and verifying the SHA-256 digest before executing any installer.

#### Scenario: Downloading update streams progress and verifies SHA-256 before install
- **WHEN** the user clicks **Update & Restart** or **Download & Open Installer** for an eligible release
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
After SHA-256 verification, Desktop SHALL use the detected update mode (Windows NSIS `/S /RESTART /D=<install_dir>`, Linux `.deb` via `pkexec`, Linux `.rpm` via `pkexec`, Linux portable `.tar.gz` atomic extraction and replacement, or interactive macOS Installer handoff), release its single-instance lock before spawning or handing off to the new binary, and fall back to opening the release page on dev builds or unsupported installs.

#### Scenario: Windows installation invokes silent NSIS with `/RESTART` and exits cleanly
- **WHEN** SHA-256 verification passes on a Windows installation
- **THEN** the desktop application invokes the verified `-setup.exe` with `/S /RESTART /D=<current_install_dir>` (triggering UAC), releases its single-instance lock, and exits once elevation succeeds so the installer replaces files and relaunches the desktop app non-elevated

#### Scenario: Linux DEB and RPM installations elevate via pkexec and restart cleanly
- **WHEN** SHA-256 verification passes on a Linux `.deb` or `.rpm` system package installation
- **THEN** the desktop application installs the package via `pkexec` (`apt-get -o APT::Sandbox::User=root install -y` / `dpkg -i` for DEB; `rpm -U --replacepkgs --nosignature` for RPM), releases its single-instance lock upon exit code `0`, spawns the updated `/usr/bin/eqntide-desktop`, and exits

#### Scenario: Linux portable `.tar.gz` extracts safely, refreshes add-ins, and restarts
- **WHEN** SHA-256 verification passes on a user-writable Linux portable installation
- **THEN** the desktop application validates all archive entries against path traversal and escaping symlinks, atomically updates the portable directory, refreshes WPS add-ins and user bridge service when configured, releases its single-instance lock, spawns the updated binary, and exits

#### Scenario: Cancelling UAC or Polkit elevation keeps the application running
- **WHEN** the user cancels the Windows UAC prompt or Linux Polkit (`pkexec`) password dialog during installation
- **THEN** the desktop application remains open, transitions back to the `Available` state with a concise cancellation notice, and allows retrying

#### Scenario: Dev builds or releases without `SHA256SUMS.txt` fall back to browser link
- **WHEN** the app runs from a Cargo `target/` build directory, lacks `pkexec` on a system Linux install, or the remote release omits `SHA256SUMS.txt` or a matching platform asset
- **THEN** the About view offers the existing **Open release** browser button instead of attempting self-modification

#### Scenario: Verified package opens for manual confirmation
- **WHEN** the exact ARM64 package passes SHA-256 verification and the session guard permits handoff
- **THEN** EqnTide opens that local package in macOS Installer and leaves installation to the user
- **AND** opening the installer does not report successful installation or trigger an automatic restart

#### Scenario: Failed handoff or cancelled installation
- **WHEN** Installer cannot open or the user cancels before installation
- **THEN** the existing version remains usable and a subsequent update check can offer the update again
- **AND** an immediate launch failure shows a retryable inline error

### Requirement: Active session guard and update cache cleanup
Before restarting to apply an update or opening macOS Installer, the desktop application SHALL warn and require explicit confirmation if an Office editing session is active or an unsaved equation draft exists, and SHALL clean up stale downloaded files in `<data_local_dir>/updates/` on startup.

#### Scenario: Active Office session or unsaved draft prompts confirmation before updating
- **WHEN** the user clicks **Update & Restart** or **Download & Open Installer** while an Office session is active or the canvas/LaTeX draft has unsaved edits
- **THEN** the About view displays an inline warning requiring explicit confirmation before downloading/restarting

#### Scenario: Stale downloaded installers are cleaned on next launch
- **WHEN** the desktop application starts up and `<data_local_dir>/updates/` contains files left over from a prior update
- **THEN** the application removes those stale files best-effort without affecting startup or user settings
