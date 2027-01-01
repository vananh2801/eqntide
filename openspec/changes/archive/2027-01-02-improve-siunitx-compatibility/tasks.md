# Tasks

## 1. Named unit denominators

- [x] 1.1 Append siunitx cases to `crates/eqntide/tests/physics/forms.tsv` with independent expected math for 1/s, J/(mol K), interleaved powers and aliases. Confirm the current failures with `cargo test -p eqntide --test physics measurements`.
- [x] 1.2 Update `format_units` in `units.rs`. Verify the new cases pass and add regressions for default and explicit power mode, literal m/s^2, mixed input, dangling separators and the 64-factor limit.
- [x] 1.3 Document both slash cases in `docs/PHYSICS.md`. Compare the new rows visually with siunitx using the reference runner in `docs/TESTING.md` and record version, options and outcomes there.

## 2. Omitted angle components

- [x] 2.1 Append all positive angle scenarios to the fixture inventory. Add rejection tests in `physics.rs` for blank-only, malformed and overlong inputs. Confirm missing fields fail before the fix.
- [x] 2.2 Update `angle` in `measurement.rs` to retain slot positions. Run `cargo test -p eqntide --test physics` and check explicit zeros, both prime marks, complete angles and decimal option scope.
- [x] 2.3 Add partial angle examples to `docs/PHYSICS.md`. Compare the new rows against siunitx and record visual results and package version in `docs/TESTING.md`.

## 3. Integration checks

- [x] 3.1 Verify both groups across all 12 directed conversions and return trips with the physics suite. Check source-free bodies, editable EMF payloads and an old reciprocal body whose source now expands differently. Confirm an edit in Word survives reopening.
- [x] 3.2 Type and paste the P1 examples in Equation and the canvas. Compare with TikZ using the same siunitx settings and confirm completion preserves argument syntax. Document any unavailable environments separately.
- [x] 3.3 Run the repository precommit checks with zero warnings and `openspec validate improve-siunitx-compatibility --strict`.
