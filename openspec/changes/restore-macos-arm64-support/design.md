# Design

## Context

The packaging entry point and its rejection test currently block both Darwin targets. The CLI can host a headless bridge and Desktop can start or attach to one. Both WPS clients already probe Application Support and try opening a custom URI. These paths alone do not demonstrate that a Mac WPS build loads JavaScript add-ins.

## Goals / Non-Goals

Keep privileged installation separate from user-owned state. Share the authenticated local bridge and update downloader across platforms. Keep the app bundle immutable after signing. Exclude a machine-wide bridge, unattended installation and any dependency on a paid Apple account.

## Decisions

### Native build and one installer

Use an ARM64 macOS runner for workspace checks and native packaging. Verify the host and each Mach-O slice before staging. Leave dependency audits for both Darwin targets intact. Derive the minimum OS from the toolchain and dependency floors, align the deployment target, bundle and installer checks, and publish the tested range.

Choose a flat product installer over drag-and-drop so one installation places /Applications/EqnTide.app, a CLI link in /usr/local/bin and a user-session launch agent. Reject unrelated destination collisions. Place the CLI and desktop in Contents/MacOS and both add-in trees in Contents/Resources. Register eqntide in Info.plist. Sign nested binaries ad hoc before signing and verifying the completed bundle. Use pkgbuild and productbuild with stable identifiers, ARM64 eligibility and numeric upgrade metadata ordered across beta and stable builds. Preserve full tag identity in asset names and About. Leave the outer package unsigned.

### Session ownership

Use a LaunchAgent for graphical logins invoking the bundled CLI by absolute path. Run the same idempotent setup on first Desktop launch so installation during an existing session works without logout. Respect disabled login items. Reuse an authenticated same-user bridge. On an occupied port with incompatible credentials, report the conflict and leave the other process intact. Handle macOS URL events on cold and warm launch, accepting only supported actions. Keep tokens out of URLs, logs and packaged resources.

### WPS profile discovery and independent Ribbon testing

The fork at worty76/eqntide@af46663 and the tester's screenshot identify two candidate profile roots and confirm that Writer can display the tab. Use only existing profile roots and keep host acceptance open. Generate one main.js per host from the ordered scripts, short physical PNG paths, an explicit enabled callback, and the full localized Ribbon callbacks (`GetLabel`, `GetScreentip`, and `GetSupertip`) declared by `ribbon.xml`. Offer a separate one-button probe without bridge or token access. Verify on a real Mac that both ribbons work and permit local bridge requests. Record host version, distribution, profile locations, supported registration format and restart requirements. Treat missing host support as a blocker for that host's acceptance. Do not assume Linux paths or bundle a Python runtime; ensure bridge token synchronization (`server/auth.rs`) also targets confirmed macOS WPS profile `jsaddons` roots alongside transactional macOS setup. Use native per-user setup with fixture tests based on observed profiles. Stage replacements beside their destinations, preserve unrelated entries, and recover previous files on partial failure. Refresh stale resources after upgrade and retry on next launch when WPS appears later. Provide a documented per-user cleanup command and separate system removal steps.

### Interactive updates

Select the exact stable package in installed ARM64 mode. Reuse the existing trusted-host downloader, progress, cancellation and session guard. Verify the final package before passing its absolute path to macOS Installer. Keep it available through handoff. On launch failure remain usable. Explain that the user must finish installation and reopen EqnTide. Stop owned processes cleanly before replacement and ensure the agent cannot restart an old binary during upgrade. Determine success from the running version on next launch. Avoid silent privileged scripts.

## Risks / Trade-offs

- Unsigned distribution can be blocked by local policy. Document checksum comparison and Apple's per-item approval flow when available. A checksum from the same release checks integrity but cannot authenticate the publisher. Never disable system protections.
- WPS permissions and APIs vary. Record failures separately for Writer and Presentation and keep standalone conversion available.
- CI cannot validate interactive prompts or WPS behavior. Use a downloaded candidate on a tester's Mac and retain redacted diagnostics.

## Migration Plan

1. Build a candidate in CI and test fresh install, upgrade, cancellation and removal on Apple Silicon before enabling tagged publication.
2. Enable the fifth asset and its validator together. Keep experimental status in the README, macOS guide and GitHub display label of the macOS package. Preserve filenames, checksums and GitHub tag semantics. Reserve release notes for changes in that version.
3. If a regression blocks distribution, revert the Mac publishing and validation changes together for future tags. Keep historical checksums intact. Remove owned startup and WPS entries before uninstalling, preserve documents and preferences, and reinstall a prior verified package if available.
