# Tasks

## 1. Fixed preview coordinate system

- [x] 1.1 Introduce a shared desktop 12 pt preview base and use it for interactive rendering; add regression coverage comparing preview dimensions at output sizes 12 pt and 36 pt at identical Zoom in standalone and Office sessions.
- [x] 1.2 Audit canvas font-dependent geometry and use the preview base for caret and overlay calculations; update affected expectations and verify clicks, selection, caret, fractions, scripts, and empty placeholders align at multiple Zoom levels and output sizes.

## 2. Output and zoom compatibility

- [x] 2.1 Preserve existing output font handling while decoupling preview size; verify by code review that Office save still uses `self.font_pt`, existing session/persistence tests pass, and standalone MathML Save remains unchanged. Reading the original font size during Edit equation is outside this change.
- [x] 2.2 Verify existing footer Zoom and Ctrl+Wheel tests pass, including bounds, increments, synchronization, pointer anchoring, disabled states, and persistence; verify LaTeX source sizing remains independent.

## 3. Integration checks

- [x] 3.1 Read and follow `.agents/skills/eqntide-precommit/SKILL.md`; complete `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` with zero warnings.
- [x] 3.2 Pass `openspec validate decouple-canvas-font-size --strict`, record automated preview regression coverage, and obtain user acceptance of the canvas display behavior through manual use; document the limits of Office round-trip verification.

## Verification notes

- Preview regression coverage passes for standalone and Office session state at 12/36 pt output sizes and 150/200/400% Zoom.
- Output code review confirms Office save still sends `self.font_pt`; session loading, font dirty tracking, and persistence paths are unchanged. Standalone Save writes raw MathML without font-size metadata, preserving its existing behavior.
- The user ran the application and confirmed that the Equation Canvas displays as intended and accepted this change. This is not a claim that every Word, PowerPoint, WPS Docs, and WPS Slides round trip was tested.
- The user identified Edit equation reading 72 pt as 13 pt as a separate issue and explicitly deferred its fix. It is outside this canvas magnification change.
- Final workspace fmt, Clippy, all-target tests, and rustdoc checks passed with no warnings. Existing ignored tests remain ignored. Strict OpenSpec validation passed.
