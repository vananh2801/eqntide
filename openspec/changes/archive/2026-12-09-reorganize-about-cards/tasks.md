# Tasks

## 1. About card layout

- [x] 1.1 Restructure `about_ui.rs` into three sibling full-width cards (application information, Updates, Support & error reports), using Settings spacing and one existing About scroll area; remove inter-card separators and duplicate headings, update affected module/method docs, and adapt the About geometry regression to verify all three cards' order, width, alignment, and control containment at minimum and wider viewports.
- [x] 1.2 Replace the metadata grid with compact wrapping icon/label/value groups, retain version and logo presentation, and use one GitHub repository hyperlink; update the repository-caption lookup and verify the existing browser-link test still dispatches the original repository URL, with layout coverage for wrapping metadata.
- [x] 1.3 Group the wrapping folder path and Open/Choose/Reset controls above the issue-report action; verify long unbroken paths stay within the card, default/custom/unavailable states retain correct enabled controls, and the existing report-folder persistence/reset and issue-URL tests pass.

## 2. Integration verification

- [x] 2.1 Run the existing update-state and About scrollbar regressions, adapting geometry assumptions where needed; verify idle/checking/up-to-date/available/error controls remain inside Updates, checks stay manual, fitting About content has no stale scrollbar after Settings navigation, and overflowing content stays accessible.
- [x] 2.2 Visually inspect About at the supported minimum and a wider viewport in Light/Dark and Solid/Image modes, including long report paths and update feedback; verify matching Settings styling, no duplicate sections, no clipping, and usable vertical scrolling.
- [x] 2.3 Read and follow `.agents/skills/eqntide-precommit/SKILL.md`; verify zero-warning completion of `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.
