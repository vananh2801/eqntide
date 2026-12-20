# Design

## Context

See `proposal.md` for the requested behavior. `app/about_ui.rs` currently places a progress bar and Cancel beneath download text and switches byte units between B, KB, and MB. `update/check.rs` checks only `/releases/latest`, rejects prereleases, compares core tuples with a special stable-after-beta case, and reconstructs a stable-only version string. The macOS package matcher uses that string for an exact filename.

`eqntide::version::SemVer` already implements strict parsing, full prerelease ordering, and display. Settings have a declarative boolean schema, field-level validation, atomic persistence, version migration, and same-version reconciliation. Update events already carry sequence numbers so stale worker results can be ignored.

This design is needed because rendering, persistent settings, release selection, and asynchronous state must change together.

## Goals / Non-Goals

**Goals:** Reuse existing version and updater primitives, make the checkbox policy explicit per check, and preserve cancellation and all platform installer guards.

**Non-Goals:** Automatic checks, separate release channels for alpha/beta/rc, new packaging formats, publication changes, new dependencies, version bumps, and other TODO sections.

## Decisions

### Reuse the shared SemVer type

Parse candidate tags after stripping the existing supported `v`/`V` prefix. Compare the full shared SemVer value against the running version and carry its full display value into `UpdateRelease`. This preserves numeric prerelease ordering and the suffix used by exact package matching. Do not change the shared version implementation or introduce a second parser or dependency; tuple-only comparison cannot distinguish beta revisions.

With opt-in off, keep the latest-stable request and current draft/prerelease rejection. With opt-in on, retrieve the repository's published release listing, follow pagination, discard drafts and invalid version tags, and choose the greatest eligible SemVer strictly above the running version. Do not use publication order or the first page as version order. Fail the check on a failed page rather than reporting a partial result as complete. Keep the existing request timeout policy, inline retry and rate-limit errors, and validate pagination destinations against the expected HTTPS GitHub API repository path before following them.

Separate candidate eligibility/comparison from asset extraction so only the selected release proceeds through the existing platform asset and URL validation. An eligible release missing an installer or manifest retains browser fallback; an invalid selected release URL remains an inline error. Retain the complete version string for About and exact macOS asset matching.

### Store a boolean in the existing settings schema

Add `include_prerelease_updates: bool`, default false, to desktop Settings and its declarative schema. Reuse immediate atomic settings saves, independent wrong-type fallback, migration, and reconciliation. A transient UI-only boolean would lose the user's choice after restarting.

Pass a snapshot of this preference into the update worker when a check starts. Draw the checkbox beneath the current check/check-again controls in the About Updates section, including busy states. Disable it while Checking, Downloading, Verifying, or Installing. For completed results or a pending restart confirmation, a change clears update notices and returns to Idle; bump the sequence counter as part of invalidating prior results. Do not start a new check until the user explicitly clicks its control. This prevents an offered prerelease from remaining actionable after opt-out and avoids adding automatic network activity.

### Replace the progress bar with one centered row

Build the download row using a wrapping horizontal layout with centered vertical alignment and the existing standard Cancel button. Keep the percentage when a positive total is known; otherwise display downloaded size alone. Remove the progress widget and its fraction calculation while retaining worker progress counters and the shared cancellation flag. Narrow windows can wrap controls without clipping.

Keep the existing size conversion divisor of 1024 squared to avoid changing the established size scale; always format its result with one decimal place and the existing MB label. Remove the B/KB branches. Examples are `0.0 MB` and `12.3 / 35.1 MB`; either repeating MB after each count or sharing the unit is acceptable when unambiguous.

### Keep the concurrent macOS work intact

`restore-macos-arm64-support` already modifies `desktop-update-check` for Installer handoff and exact stable package selection. This change broadens release eligibility, while preserving its platform-specific actions, verified downloads, and user approval. Reconcile overlapping modified requirement blocks before eventual archive so neither delta overwrites the other's scenarios. Do not edit that change's artifacts as part of this capture.

## Risks / Trade-offs

- Paginated checks cost more API requests than stable-only checks. Keep them explicit, retain timeouts and rate-limit feedback, and test failures on later pages.
- A checkbox rendered inside only one state can disappear after checking. Cover Idle, completed results, and busy-state layouts in UI tests.
- Dropping the prerelease suffix can pick the wrong asset or show a misleading version. Exercise full-version metadata with platform asset fixtures, including the exact Mac filename.
- Shared spec blocks overlap the unfinished macOS change. Compare both changes during review and preserve both sets of scenarios when syncing or archiving.

## Migration Plan

Existing users receive false through normal settings reconciliation; previously opted-in users retain their choice when settings migrate to a newer build. No settings format version or application version bump is required. Reverting the feature leaves the boolean to be dropped by the existing unknown-key handling; no user documents or installer formats change.
