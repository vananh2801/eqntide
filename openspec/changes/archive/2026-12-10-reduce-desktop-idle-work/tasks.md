# Tasks

## 1. Native automation and isolated benchmark setup

- [x] 1.1 Prepare a development-only native input tool for KDE Wayland and document its invocation; verify real move, click, and text input against the identified benchmark window with visible-state evidence, and verify abort releases held keys/buttons.
- [x] 1.2 Implement temporary benchmark configuration/local-data setup without replacing the real display runtime directory; verify settings, lock, and IPC paths are isolated, the launched PID belongs to the selected binary, and the user's original preferences remain unchanged after cleanup.
- [x] 1.3 Build a source-matched baseline release and record revision, binary hash, renderer/adapter, protocol, scale, geometry, theme, zoom, category, and focus; verify a smoke run reaches the expected empty editor and report any failure to reproduce the observed CPU symptom.

## 2. Resource collection and state-driven scenarios

- [x] 2.1 Add monotonic process/thread sampling for CPU normalized per core, kernel disk-write accounting, character I/O, syscall/scheduling deltas, and settings content/replacement tracking; verify calculations with fixed sampler fixtures and confirm IPC character writes are not reported as disk writes.
- [x] 2.2 Add opt-in bounded in-memory diagnostics for production runner events, repaint causes/pass/deadline, UI passes, actual paint/present work, IME/platform changes, and preference flushes; verify no diagnostic export occurs inside measured intervals and instrumentation is disabled by default.
- [x] 2.3 Automate verified empty-canvas, stationary sidebar/palette hover, every-category, fixed-formula, focus-loss, and minimize/restore scenarios; verify focus/geometry before input, retain state evidence, and invalidate repetitions with unexpected input or incorrect transitions.
- [x] 2.4 Document and run the baseline workload with at least five seconds of settling, thirty seconds of measurement, and three repetitions per case; deliver raw samples and per-case summaries linking high CPU to event/UI/paint counters, and distinguish observed file writes from IPC wakeups.

## 3. Measured idle-work repair and regression coverage

- [x] 3.1 Attribute the reproduced busy loop to concrete repaint, native input/IME, caret, scroll/hover, or background activity and implement the smallest necessary repair; verify targeted regression coverage reproduces the cause before the repair and passes afterward, including valid multi-pass followups and newly arriving work. Record why other suspected causes did not require changes.
- [x] 3.2 Ensure focus loss and minimized/reported-occluded states stop visual-only caret/render work while background completion and activation remain serviceable; verify focused caret timing/reset when blinking is enabled, preserve existing steady-caret behavior when disabled, and verify hidden-window completion, restoration, and current-content display through targeted tests and native state transitions.
- [x] 3.3 Prevent unchanged preference selections, idle passes, and passive hover from causing redundant saves while preserving actual-edit atomic persistence and drag coalescing; verify filesystem tests cover unchanged content/replacements and changed category/zoom values, and document the behavior with the benchmark instructions.

## 4. Matched benchmark comparison and integration verification

- [x] 4.1 Build the candidate with release options and diagnostic settings matching the baseline, replay the exact native workload, and deliver raw before/after samples plus CPU, file-write, preference-replacement, UI-pass, and presentation comparisons for every case; verify no category retains an unexplained busy loop and no settled interval has recurring application file writes.
- [x] 4.2 Confirm representative idle, hover, editing, and restoration cases on supported software/glow paths and the final uninstrumented release; verify hover/scroll response, formula output, undo/redo, caret reset, LaTeX debounce, and available native IME composition/commit, recording unsupported platforms or unmeasured latency explicitly.
- [x] 4.3 Review the scoped diff using `.agents/skills/eqntide-precommit/SKILL.md` and pass `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`; run applicable script/dependency checks if those files changed, and verify `openspec validate reduce-desktop-idle-work --strict` passes with the completed evidence linked from this change.
