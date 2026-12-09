# Tasks

## 1. Mode transitions and lifetime

- [x] 1.1 Add documented transient notification state and cohesive canvas helpers using the existing effective Text/Math predicate; verify deterministic tests cover silent initialization, both transition directions, same-mode movement, and replacement rather than queuing.
- [x] 1.2 Implement 80 ms fade-in, 700 ms hold, 120 ms fade-out, and bounded repaint scheduling using UI time; verify boundary-time tests, timer restart on a new transition, no restart on same-mode input, and expiry independent of caret blinking.

## 2. Canvas integration and lifecycle

- [x] 2.1 Observe mode after input processing across early shell keyboard handling, late canvas handling, pointer placement, Enter, deletion, undo/redo, and palette actions; verify interaction tests produce the final mode label without duplicate events and retain existing text-boundary behavior.
- [x] 2.2 Reset notification and observation baseline on widget/window focus loss, disabled editing, command entry, view changes, and equation/session replacement; verify focus round trips and suppressed transitions never replay stale labels, including paths that skip canvas drawing.

## 3. Popup painting and placement

- [x] 3.1 Paint a passive theme-aware label with 13 DIP UI text, 8/4 DIP padding, 8 DIP radius, solid background, subtle shadow, and no border; verify rendered label dimensions remain stable across equation zoom and pointer/keyboard input passes through with unchanged scroll extents.
- [x] 3.2 Capture a fixed popup position below the caret at each mode transition with an 8 DIP gap and horizontal centering; verify same-mode caret movement and typing leave that position unchanged; add horizontal clamping, above-caret fallback, viewport clipping, and suppression for offscreen or stale/missing geometry. Verify geometry and rendering cases for each viewport edge, scrolling, zoom, nested slots, and pending background rendering.
- [x] 3.3 Avoid covering in-canvas IME preedit and discard feedback when command entry opens; verify composition text remains readable, command entry retains focus, and dismissing command entry does not restore an old mode label.

## 4. Integration verification

- [x] 4.1 Visually verify Light/Dark modes, image background with low canvas opacity, default/minimum window size, 150% and 400% equation zoom, and integer/fractional display scales; confirm spacing, contrast, shadow clipping, fast mode changes, and automatic hiding match the spec.
- [x] 4.2 Read and apply `.agents/skills/eqntide-precommit/SKILL.md`, review the scoped diff, and pass `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` with zero warnings.
- [x] 4.3 Run `openspec validate canvas-mode-popup --strict` and review the completed implementation against every delta-spec scenario; completion requires successful validation and no unresolved behavior mismatch.
