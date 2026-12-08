# Tasks

## 1. Remove unused desktop asset chains

- [x] 1.1 Recheck UI callers for the five Tabler names, remove the secondary `square-root-2`, `underline`, and `omega` sidebar assignments, and tighten the existing sidebar assignment test to require exactly one icon per group; verify the remaining first-icon assignments match the existing 13 categories.
- [x] 1.2 Remove `square-root-2`, `underline`, `omega`, `dots`, and `file-upload` from renderer lists and Rust embedding, delete their five Tabler SVGs and desktop PNGs, and regenerate the desktop manifest; verify 31 Tabler SVGs, 28 desktop entries, and four ribbon entries remain, with no changes to palette, brand, or Office/WPS ribbon outputs.
- [x] 1.3 Extend the existing Python asset inventory test to check exact desktop PNG stems and manifest keys against expected renderer names; run `python3 -m unittest discover -s tests/python -p test_icons.py` and both `python3 scripts/assets/render_icons.py --check` and `python3 scripts/assets/generate_palette_icons.py --check`, requiring success.
- [x] 1.4 Run existing desktop tests covering sidebar layout, text-only Custom, and Batch DOCX empty state; verify the five removed textures are unnecessary, current controls remain intact in Light/Dark themes, and the theme delta accurately describes the controls-only empty state.

## 2. Integration verification

- [x] 2.1 Read and follow `.agents/skills/eqntide-precommit/SKILL.md`; verify `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` all pass with zero warnings.
- [x] 2.2 Review the final diff for exactly the intended asset removals, registration/test updates, and planning artifacts; verify `openspec validate remove-unused-tabler-icons --strict` succeeds and no unrelated generated assets changed.
