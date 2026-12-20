# Tasks

## 1. Persist the update policy

- [x] 1.1 Add `include_prerelease_updates` to desktop Settings and its boolean schema with default false. Extend settings tests to verify both round trips, missing and wrong-type defaults, preservation of other fields, version migration, and same-version reconciliation with no repeated idle writes.

## 2. Select newer stable and prerelease versions

- [x] 2.1 Refactor release comparison to reuse `eqntide::version::SemVer` and retain the full version in selected metadata. Verify stable-to-newer-prerelease, beta.2-to-beta.10, beta-to-rc, beta-to-matching-stable, equal versions, downgrade rejection, and stable-only filtering with release fixtures.
- [x] 2.2 Add the prerelease-enabled published release listing with pagination while retaining the stable-only latest-release path. Verify unordered pages, a highest version on a later page, empty results, ignored draft and malformed entries, invalid JSON, timeouts, rate limits, later-page errors, and rejected pagination destinations using local HTTP fixtures without live GitHub requests.
- [x] 2.3 Pass the selected policy snapshot into the asynchronous check worker and preserve sequence handling. Verify duplicate-check prevention and stale-event rejection with app event tests.
- [x] 2.4 Verify full prerelease suffixes survive platform asset selection and UI metadata, including exact macOS package names, missing-asset/manifest browser fallback, and existing trusted-URL rejection. Update update-related type and function documentation that currently describes all candidates as stable-only; verify those docs match both policies.

## 3. Render the compact About controls

- [x] 3.1 Add the checkbox below check controls across update states, save changes immediately, and clear notices and prior results without starting a check. Verify default and restored states, both toggle directions, disabled busy states, invalidation of a previously offered prerelease, and zero network-triggering worker starts on toggle or navigation using About UI and event tests.
- [x] 3.2 Remove the download progress bar and center the existing Cancel button beside download text. Always format counts in MB with one decimal place. Verify known, unknown, zero, and small sizes, percentage behavior, centered row geometry at normal width, wrapping without clipping at narrow width, and cancellation returning to Available using the existing download UI tests.
- [x] 3.3 Update README update guidance and the stable-only wording in `docs/MACOS.md` to explain the default-off saved opt-in, strictly newer version rule, and preserved platform-specific installer flow. Verify the documented labels and behavior against the implemented About controls and tests.

## 4. Integrated validation

- [x] 4.1 Review the final diff against the repository coding conventions and both active update-related changes. Verify existing platform handoff, checksum, cancellation, active-session, and settings tests still pass alongside the new tests, without changing the macOS change artifacts.
- [x] 4.2 Run `openspec validate improve-update-controls --strict` and all required workspace checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`. Resolve every warning and failure before marking this task complete.

## Workflow follow-up

- Implementation review and Windows/Linux manual update testing completed before archive.
- Reconciled the shared download requirement with `restore-macos-arm64-support` during sync so future macOS sync retains prerelease eligibility and both platform actions. The remaining macOS change stays active.

## Validation record

- Passed formatting, warning-free workspace Clippy, warning-free workspace rustdoc, and strict OpenSpec validation.
- Passed all workspace targets with `RUST_TEST_THREADS=1 cargo test --workspace --all-targets --locked`.
- The initial parallel workspace run failed in the existing, unchanged `macos_wps::tests::late_install_repairs_credentials_and_preserves_foreign_entries` test with `WPS setup is already running`. That test passed in isolation and in the full sequential run. No macOS WPS source or existing change artifact was modified during implementation verification; the shared macOS delta was reconciled later during spec sync.

- Release validation passed through `v1.13.2-beta.2`, `v1.13.2-beta.3`, and stable `v1.13.2`. The Linux prerelease binary identity issue found in beta.1 was fixed in `1cae814` and checked in subsequent release binaries.
- Stable CI passed on Linux, Windows, and macOS: https://github.com/vananh2801/eqntide/actions/runs/50607652681.
- Live GitHub updater checks verified beta-to-beta and beta-to-stable selection, both prerelease policies, downgrade rejection, platform asset selection, download cancellation, SHA-256 verification, and Linux binary versions.
- The user confirmed Windows/Linux beta-to-beta updates and completed beta-to-stable testing successfully. No manual macOS update test is claimed.
- Archive sync validation passed for all 43 main specs and strict validation of this change before moving it. The remaining macOS change still has a pre-existing strict-validation warning about the length of its untouched `Inline About feedback and safe browser download link` requirement.
- Before the archive commit, reran all four required workspace gates successfully with zero warnings: formatting, Clippy, serial all-target tests (960 passed, 8 ignored), and rustdoc.
