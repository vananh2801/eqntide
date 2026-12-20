# Spec Delta

## MODIFIED Requirements

### Requirement: Stable-only GitHub Release evaluation and SemVer comparison
With prerelease updates disabled, the checker SHALL query EqnTide's GitHub `/releases/latest` endpoint and reject drafts, prerelease payloads, and prerelease tags. With prerelease updates enabled, it SHALL consider published stable and prerelease versions. In either mode it SHALL offer only an eligible version strictly above the running version by full SemVer precedence, selecting the highest eligible version when evaluating a release listing.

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
- **WHEN** prerelease updates are disabled and a release payload is marked `draft` or `prerelease`, or has a non-stable or unparseable tag (e.g. `v0.12.0-rc.1`)
- **THEN** the update checker MUST NOT treat it as an available stable update

#### Scenario: Opt-in permits stable to newer prerelease
- **WHEN** the running version is `1.13.2`, prerelease updates are enabled, and the highest published eligible release is `v1.14.0-beta.1`
- **THEN** the checker offers `v1.14.0-beta.1`

#### Scenario: Prerelease identifiers use numeric SemVer precedence
- **WHEN** prerelease updates are enabled and the running version is `1.14.0-beta.2` with published `v1.14.0-beta.10`
- **THEN** the checker offers `v1.14.0-beta.10`

#### Scenario: Release selection is independent of publication order
- **WHEN** prerelease updates are enabled and the published releases include `v1.14.0-rc.1`, `v1.14.0-beta.10`, and `v1.13.3` in any order
- **THEN** the checker selects `v1.14.0-rc.1` if it is strictly newer than the installed version

#### Scenario: Equal and older candidates never become updates
- **WHEN** every eligible release has SemVer precedence equal to or below the installed version
- **THEN** the checker reports that the installed version is up to date, regardless of the checkbox state
- **AND** `1.14.0 stable` never updates to `1.14.0-beta.1`

#### Scenario: Draft and malformed entries do not hide valid releases
- **WHEN** the prerelease-enabled release listing contains draft entries or unparseable tags alongside valid newer releases
- **THEN** those invalid entries are excluded and the highest valid eligible version is evaluated normally

#### Scenario: Paginated release results contain a higher version on a later page
- **WHEN** the prerelease-enabled release listing has multiple pages and a later page contains the highest eligible version
- **THEN** the checker considers that page before selecting the update
- **AND** a failed page request produces a retryable inline error instead of a partial up-to-date result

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

## ADDED Requirements

### Requirement: Explicit prerelease update preference in About
The About Updates section SHALL show an `Include prerelease updates` checkbox below the update-check controls. Changing it SHALL persist the choice and clear previous check results without initiating a network request. The checkbox SHALL be disabled while checking, downloading, verifying, or installing an update.

#### Scenario: Toggling prerelease eligibility remains offline
- **WHEN** the user toggles the checkbox while the updater is idle or displaying a completed check result
- **THEN** the choice is saved and the updater returns to its idle check control without issuing a network request
- **AND** a release offered under the previous choice is no longer actionable until another explicit check

#### Scenario: Busy update operation keeps its selected policy
- **WHEN** an update is checking, downloading, verifying, or installing
- **THEN** the checkbox remains visible but disabled and the active operation keeps its original policy

### Requirement: Compact download status with megabyte counts
The About download view SHALL omit the progress bar and place Cancel beside the download status with vertically centered alignment when width permits. Every displayed byte count SHALL use MB rounded to one decimal place, including small and zero values. When total size is unknown or zero, the view SHALL show only the downloaded amount and omit the percentage and total.

#### Scenario: Known total renders a centered status and cancellation row
- **WHEN** an update is downloading with a positive known total size and sufficient horizontal space
- **THEN** the view displays version, percentage, downloaded and total MB with one decimal place alongside a vertically centered Cancel button
- **AND** no progress bar is rendered

#### Scenario: Small and zero byte counts retain MB formatting
- **WHEN** the download begins or fewer than one megabyte has arrived
- **THEN** the displayed amount uses one decimal place and the MB unit, including `0.0 MB`, without switching to B or KB

#### Scenario: Unknown total retains usable cancellation
- **WHEN** the total download size is unknown or zero
- **THEN** the view displays the downloaded amount in MB and Cancel without an invented total, percentage, or progress bar

#### Scenario: Narrow windows keep download controls accessible
- **WHEN** the window cannot fit the status and Cancel on one row
- **THEN** the status and button wrap without horizontal clipping and Cancel remains operable

### Requirement: Full prerelease identity in update metadata
The updater SHALL retain the full selected version including prerelease identifiers in available-update text, download and installation status, and platform asset matching. It SHALL apply the same trusted URL, checksum, session guard, and installer eligibility rules to prereleases as to stable releases.

#### Scenario: Prerelease suffix survives through installer selection
- **WHEN** an eligible release is `v1.14.0-beta.10`
- **THEN** About displays `1.14.0-beta.10` throughout the update operation
- **AND** version-specific package selection uses the full version, including `eqntide-1.14.0-beta.10-macos-arm64.pkg` on an eligible Mac installation

#### Scenario: Missing eligible installer keeps browser fallback
- **WHEN** a newer prerelease lacks the matching platform asset or checksum manifest
- **THEN** the updater uses its validated browser fallback rather than attempting an unverified installation
