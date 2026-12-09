# Tasks

Planning note: `design.md` is deliberately skipped because this change uses the existing sidebar state and needs no architectural, dependency, data-model, migration, or unresolved technical decisions. The schema's conditional design criteria do not apply.

## 1. Sidebar tooltip behavior

- [x] 1.1 In `apps/desktop/src/app/shell.rs`, attach category-name hover text only when `sidebar_collapsed` is true, preserving button click handling and accessible names; verify expanded buttons show no tooltip and collapsed buttons show the category name.
- [x] 1.2 Add focused sidebar regression coverage alongside existing desktop navigation tests for expanded and collapsed hover behavior, switching modes, and accessible names in both modes; verify tooltip presence through tooltip popup state or layer content rather than merely finding category text already present in expanded labels, and run the focused tests successfully in Light and Dark modes.

## 2. Workspace verification

- [x] 2.1 Follow `.agents/skills/eqntide-precommit/SKILL.md`, review the implementation diff, and pass all required checks with zero warnings: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.
