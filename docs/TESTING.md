# EqnTide Testing & Visual Inspection Runbook

Active commands for verifying the five-crate workspace, Office/WPS add-ins, assets, and visual exports.
Historical per-change verification matrices, MathType record-102 empirical probes, and physics package comparison tables live in [VERIFICATION_HISTORY.md](VERIFICATION_HISTORY.md).
Workspace architecture baseline notes live in [REFACTOR_BASELINE.md](REFACTOR_BASELINE.md); native Office host procedures live in [OFFICE_ADDIN_NATIVE_TESTS.md](OFFICE_ADDIN_NATIVE_TESTS.md).

## 1. Unified Verification Runner (Recommended)

Run from the repository root:

```bash
python3 scripts/checks/verify.py --fast   # Diff-scoped pre-commit gate (affected crates + matching Python/WPS/sync checks)
python3 scripts/checks/verify.py --full   # Full CI / release parity gate (workspace fmt/clippy/test/doc, deny, sync, Python, WPS)
```

## 2. Shared Test Suite Runners

```bash
./tests/run_all.sh --quick   # Workspace unit/integration tests + Python + WPS (skips visual PNG export)
./tests/run_all.sh           # All suites above + opt-in visual PNG export
./tests/run_all.sh --visual  # Export white-background visual inspection PNGs only
```

On Windows (Command Prompt or PowerShell, no Git Bash/WSL required):

```bat
py -3 -m pip install -r addins/shared/test-requirements.txt
.\tests\run_all.bat --quick
.\tests\run_all.bat
.\tests\run_all.bat --visual
```

## 3. Targeted Test Tiers

### Tier 1 — Rust Workspace & Crate-Scoped Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
```

During fast inner-loop development, scope to the crate under edit:

```bash
cargo test -p eqntide --locked
cargo test -p eqntide-editor --locked
cargo test -p eqntide-bridge --locked
cargo test -p eqntide-cli --locked
cargo test -p eqntide-desktop --locked
```

Focused integration suites:
- Cross-format matrix: `cargo test -p eqntide --test conversion_matrix --test cross_conversion --locked`
- Physics & `siunitx` matrix (offline): `cargo test -p eqntide --test physics --locked`
- Physics TeX reference check (requires `pdflatex`, trusted fixtures only): `cargo test -p eqntide --test physics -- --ignored --nocapture`
- MTEF source fidelity matrix: `cargo test -p eqntide --test source_fidelity_matrix --locked`
- Desktop file-drop regressions: `cargo test -p eqntide-desktop --locked drop` (`EQNTIDE_DROP_CAPTURE=1` saves software screenshots)

### Tier 2 — Workspace Architecture, Licenses & Release Checks

```bash
cargo check -p eqntide -p eqntide-editor --locked
python3 scripts/checks/check_workspace.py
python3 scripts/packaging/check_release.py
cargo deny --all-features --workspace --locked check advisories licenses bans sources
```

### Tier 3 — Office Add-ins (Word `.dotm`, PowerPoint `.ppam`, WPS JS) & Assets

Python packaging, VBA/Ribbon structure, locales, and icons:

```bash
python3 -m pip install -r addins/shared/test-requirements.txt
python3 -m unittest discover -s tests/python -p "test_*.py" -v
python3 scripts/sync_addin_locales.py --check
python3 scripts/sync_addin_shared.py --check
python3 scripts/assets/render_icons.py --check
python3 scripts/assets/generate_palette_icons.py --check
```

WPS Writer & Presentation JavaScript checks:

```bash
node scripts/checks/check_addin_scripts.js
npm ci --prefix tests/wps
npm test --prefix tests/wps
```

Rebuild `.dotm`/`.ppam` after VBA, builder, shared helper, or embedded Ribbon/icon edits (`--ui-only` is insufficient for VBA changes):

```bash
python3 addins/word/build_dotm.py
python3 addins/powerpoint/build_ppam.py
```

Regenerate desktop palette SVGs after palette catalog or SVG builder edits:

```bash
python3 scripts/assets/generate_palette_icons.py
python3 scripts/assets/generate_palette_icons.py --check
```

### Tier 4 — Opt-In Visual Export & Manual Benchmarks

`crates/eqntide/tests/export_verification.rs` is marked `#[ignore]` so routine `cargo test --workspace` stays fast. Export white-background inspection sheets explicitly when changing `render/`, `omml/`, `mtef/`, or `catalog/`:

```bash
cargo test -p eqntide --test export_verification --locked -- --ignored --nocapture
```

Inspect `target/test_exports/visual/INDEX.md`, `14_roundtrip_p1.png`, `14_roundtrip_p2.png`, `15_layout_edge_cases.png`, and `catalog/*.png` for baseline balance, script/limit spacing, matrix alignment, accent clearance, and roundtrip parity.

Manual performance and idle benchmarks:

```bash
cargo test -p eqntide --test perf_benchmark --release -- --ignored --nocapture
cargo test -p eqntide-cli performance --release -- --ignored --nocapture
EQNTIDE_ICON_BENCH_DIR=/tmp/eqntide-icon-benchmark cargo test -p eqntide-desktop --release --locked icon_rendering_benchmark -- --ignored --nocapture
```

For real-input desktop idle and TikZ replay benchmarks, see [DESKTOP_IDLE_BENCHMARK.md](DESKTOP_IDLE_BENCHMARK.md).

## 4. Test Layout Inventory

- Engine integration suites: `crates/eqntide/tests/` (`conversion_matrix.rs`, `cross_conversion.rs`, `export_verification.rs`, `perf_benchmark.rs`, `physics.rs`, `source_fidelity_matrix.rs`).
- Unit tests: co-located `#[cfg(test)] mod tests`, `tests.rs`, or focused `tests/*.rs` submodules (<400 lines for new suites; avoid appending to multi-thousand-line legacy test files).
- Python packaging, add-in, workflow, and script tests: `tests/python/test_*.py`.
- WPS JavaScript regression suites: `tests/wps/test_*.js` (with `entry_scripts.js` and `helpers/`).
- Shared XML/OLE/EMF fixtures: `tests/fixtures/`.
