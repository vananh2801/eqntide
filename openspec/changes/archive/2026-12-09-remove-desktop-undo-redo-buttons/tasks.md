# Tasks

## 1. Remove footer history controls

- [x] 1.1 Remove Undo/Redo buttons, their exclusive separator/spacing, and the unused footer icon helper from `shell.rs`; adapt footer geometry and icon tests and verify the remaining controls align at minimum window size in standalone and Office modes under both themes.
- [x] 1.2 Update focus-retention and dirty-draft UI tests to stop clicking removed controls while preserving coverage for palette, output target, Font size, Zoom, navigation, and Save gating; verify the affected tests pass and footer Undo/Redo controls are absent.

## 2. Verify focused keyboard history

- [x] 2.1 Add input-event regressions for Canvas Ctrl+Z and both Redo chords, including source synchronization; verify they restore the expected equation states and maintain Canvas focus.
- [x] 2.2 Add input-event regressions for LaTeX source Undo/Redo, including an invalid draft and switching focus between both surfaces; verify source actions use text history, valid results synchronize normally, and Canvas actions use equation history.
- [x] 2.3 Verify existing Settings tests still list Undo/Redo shortcuts and reject their reassignment to palette entries without changes to shortcut definitions.

## 3. Integration checks

- [x] 3.1 Follow `.agents/skills/eqntide-precommit/SKILL.md` and pass `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` with zero warnings; validate the change with `openspec validate remove-desktop-undo-redo-buttons --strict`.
