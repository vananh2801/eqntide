## MODIFIED Requirements

### Requirement: In-app update download with progress, cancellation, and SHA-256 verification
When a newer release eligible under the selected prerelease preference includes a matching platform installer/archive and a trusted `SHA256SUMS.txt` manifest, the desktop application SHALL allow the user to trigger an in-app download on a background thread showing inline progress and a **Cancel** control, enforcing HTTPS and a strict GitHub asset redirect host allowlist, writing atomically under `<data_local_dir>/updates/`, and verifying the SHA-256 digest before executing any installer.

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

### Requirement: Full prerelease identity in update metadata
The updater SHALL retain the full selected version including prerelease identifiers in available-update text, download and installation status, and platform asset matching. It SHALL apply the same trusted URL, checksum, session guard, and installer eligibility rules to prereleases as to stable releases.

#### Scenario: Prerelease suffix survives through installer selection
- **WHEN** an eligible release is `v1.14.0-beta.10`
- **THEN** About displays `1.14.0-beta.10` throughout the update operation
- **AND** version-specific package selection uses the full version, including `eqntide-1.14.0-beta.10-windows-x64-setup.exe` on Windows and `eqntide-1.14.0-beta.10-linux-x64.{deb,rpm,tar.gz}` on Linux

#### Scenario: Missing eligible installer keeps browser fallback
- **WHEN** a newer prerelease lacks the matching platform asset or checksum manifest
- **THEN** the updater uses its validated browser fallback rather than attempting an unverified installation
