# Design

## Context

See `proposal.md` for motivation and `specs/desktop-ui-theme/spec.md` for the layout contract. `about_ui.rs` currently wraps every section in one `full_width_card`; Settings already uses separate cards with `SPACE_MD` gaps. Existing About tests exercise card geometry, first-frame scrollbar behavior, update states, browser links, and report-folder persistence.

This design records the layout decisions needed before coding: metadata wrapping, section ownership, and preserving scroll behavior as the number of cards changes.

## Goals / Non-Goals

**Goals:** Reuse the established card widget and theme tokens, keep drawing responsibilities local to About, and constrain variable text to the card width.

**Non-Goals:** Introduce another layout framework, change shared Settings styling, move report-folder preferences to Settings, or change update/report side effects.

## Decisions

### Keep one page scroll area with three sibling cards

Retain the existing Back button and isolated `about-scroll` identity. Render the information card, Updates card, and Support & error reports card inside the same vertical scroll area, using `full_width_card` and the same `SPACE_MD` gaps as Settings. Avoid nested cards and per-card scroll areas; these add visual weight and complicate overflow. Remove the old inter-section separators rather than drawing them across card gaps.

Keep existing helpers for update actions and folder management where useful, but make heading ownership explicit: one heading per card, with no repeated folder subheading inside the support card. Small private drawing helpers can separate card composition from interaction logic without changing shared widget APIs.

### Keep metadata compact and preserve distinct links

Use an 80px logo beside a vertically centered three-row information block: version, wrapping description, then metadata. Keep the metadata inside the text column to the right of the logo rather than beneath the whole header. Replace the two-column vertical metadata grid with a wrapping row of author, license, and repository groups, retaining their assigned icons. Render each icon/caption group together, showing the author name alone and the license as **MIT License**, without Author/License prefixes. Use a 4px icon-to-caption gap and a 12px gap between groups, with no trailing spacer. Use **GitHub** as the repository hyperlink text to avoid a separate label repeating the same destination; preserve the existing repository URL as its target.

Keep version presentation through `app_version()`, including prerelease suffixes. Keep the issue-report button in the support card, since it opens a different destination. A separate metadata card would split a small set of related application facts and add unnecessary height.

### Put report creation and report files in one support card

Render the muted wrapping folder path directly below the card heading, followed by a wrapping action row ordered **Open folder**, **Choose folder…**, **Reset default**. Place the existing issue-report action below the folder controls with the shared section gap. Preserve the default-path hint, unavailable-path handling, and enabled conditions. Do not truncate the path as the only means of fitting it: users need to inspect the resolved destination, including long unbroken directory names.

Keep folder persistence, asynchronous chooser events, validated issue URLs, and manual update triggers unchanged. Do not duplicate controls in Settings or create another Support heading beneath the card title.

### Verify observable layout and retain interaction coverage

Adapt the existing About geometry test to find all three sibling card surfaces and assert order, matching width, non-overlap, and control containment at the supported minimum and a wider viewport. Update text-based repository link lookup if the hyperlink caption changes. Exercise long metadata/path content and all update states, including errors and available releases, without making external network requests.

Keep the existing Settings-to-About scrollbar regression meaningful: fitting content must hide its scrollbar immediately, while genuinely overflowing content scrolls. Visually inspect Light/Dark and Solid/Image modes to assess density and wrapping, which geometric checks cannot fully establish.

## Risks / Trade-offs

- Three card margins can increase page height -> Use compact metadata and shared spacing; allow vertical scrolling when content genuinely overflows rather than shrinking controls.
- Long unbroken paths or release/error text can expand immediate-mode layouts -> Bound text layout to available width and verify long-content cases.
- Relocating controls can break tests tied to a single parent card or literal URL caption -> Update geometry and text lookup assertions while retaining URL dispatch and persistence checks.
- Shared frame or scroll changes could affect other tabs -> Reuse the current widgets unchanged; keep this implementation local to About.

## Migration Plan

No settings or data migration is needed. Ship the About rendering and corresponding regression updates together. Reverting those changes restores the previous presentation without changing saved report-folder preferences or update state contracts.
