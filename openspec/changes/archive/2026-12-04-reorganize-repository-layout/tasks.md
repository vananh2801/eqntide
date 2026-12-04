# Tasks

This change uses `skip_specs: true`: preserve existing functional requirements and follow the source/package mappings in `design.md`. Every task below is implementation work; creating this checklist does not perform the moves.

## 1. Group add-ins and shared VBA build inputs

- [x] 1.1 Move the four host directories to `addins/word/`, `addins/powerpoint/`, `addins/wps-docs/`, and `addins/wps-slides/`; move the two shared Python helpers and both requirements files to `addins/shared/`. Verify the mapping against `design.md`, preserve file modes, and confirm no compatibility copies or symlinks remain at the old source paths.
- [x] 1.2 Update both VBA builders, dependency includes, and Python test loaders for the new host/shared paths; install `addins/shared/test-requirements.txt`, run both full builders from the repository root and an unrelated working directory, and run the Word, PowerPoint, FILETIME, and icon Python test modules to verify archive contents against sources.
- [x] 1.3 Update asset tools and icon tests to target the new WPS source directories while retaining `assets/` outputs; verify with the existing brand, Ribbon, and palette `--check` modes, repairing path-dependent manifests or regenerating only as needed.
- [x] 1.4 Update JavaScript test source paths and `tests/wps/package.json`; verify both relocated `main.js` files with `node --check` and run `npm test --prefix tests/wps` after `npm ci --prefix tests/wps` if dependencies are absent.
- [x] 1.5 Map bridge routes to the new source directories while retaining installed-first lookup and all containment/token guards; extend focused tests for both host mappings and precedence, then run the bridge server Rust tests including existing traversal rejection cases.
- [x] 1.6 Update the current guides, README, and `NOTICE` for add-in/shared helper source locations and builder commands; verify documented paths exist and attribution for `excel_press.py` is retained.

## 2. Organize scripts and preserve packaged execution

- [x] 2.1 Move all 15 scripts into the three groups listed in `design.md`, updating repository roots, sibling imports, cross-directory imports, dynamic test imports, and usage text; compile relocated Python files and verify developer check tools run from both the repository root and an unrelated working directory using absolute script paths.
- [x] 2.2 Update native packaging to map the new source paths to the existing staged add-in directories and flattened `scripts/<name>` paths; update affected Python test loaders and run the native integration, icon, and release-validation suites to verify installed-path and payload assertions without changing release names or identities.
- [x] 2.3 Make Bash, batch, PowerShell, and Python installation helpers resolve source and installed layouts coherently, including nested helper calls, binary lookup, session digest inputs, and startup/service paths; extend existing isolated installation tests for the new source layout and retained staged layout, run them without altering the real user profile, and parse supported shell/PowerShell scripts.
- [x] 2.4 Update all three workflows, path filters, dependency installation, builders, Python compilation, JavaScript checks, NSIS invocation, and `tests/run_all.sh`; validate workflows with YAML parsing and actionlint, and verify every referenced repository entry point exists. Record unavailable Windows parser/runtime checks for the existing Windows CI job.
- [x] 2.5 Update script command examples and both repository skills' targeted check paths for nested scripts and add-ins; verify instructions resolve to real files and keep packaged Linux hooks, startup commands, and installer paths unchanged.

## 3. Consolidate documentation

- [x] 3.1 Move `CODING_CONVENTIONS.md`, `KNOWN_ISSUES.md`, and `tests/TESTING.md` to `docs/`, and `screenshots/` to `docs/screenshots/`; verify the destination files and image references, while retaining root README, agent instructions, license, and notice files.
- [x] 3.2 Repair relative links and current commands in moved guides, README, agent instructions, and repository skills; verify file links and referenced paths, and confirm the testing guide still points to the unchanged `tests/` suites and runner.
- [x] 3.3 Update `.gitignore` for relocated builder intermediates; verify representative generated paths with `git check-ignore` and confirm existing `target/`, `dist/`, and `/skills/` exclusions remain effective.
- [x] 3.4 Audit old directory and command references with `rg`; classify intentional installed paths, bridge URLs, unchanged main-spec source examples, and archive history separately, and resolve stale live source references without rewriting runtime identities, main specs, or archived changes.

## 4. Verify the integrated refactor

- [x] 4.1 Run the relocated release and asset check tools and `tests/run_all.sh --quick`; verify source lookup, rebuilt Office archives, native staging, and both WPS suites work together, with no setup performed against the real user profile.
- [x] 4.2 Follow the updated EqnTide precommit skill and pass `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` with zero warnings.
- [x] 4.3 Review the final diff for file moves and necessary path adaptations; verify Rust crate locations, versions, public APIs, installed paths, bridge URLs, WPS identities, and release naming are unchanged, and report any Windows-specific checks that still require CI.
- [x] 4.4 Validate the completed planning artifacts with `openspec validate reorganize-repository-layout --strict`, inspect change status, and mark implementation tasks complete only when their stated checks pass.

## Validation notes

- [CI run 47270967162](https://github.com/vananh2801/eqntide/actions/runs/47270967162) passed Windows/Linux workspace checks, dependency policy, Python/WPS regressions, native batch smoke tests, PowerShell parsing, and native package builds for commit `5164d72`.
- Installer and uninstaller icons resolve from the staged package; NSIS compilation passed locally with isolated staging inputs and on Windows CI after correcting the relocated installer path.
- Manual smoke tests on Windows and Fedora Linux were confirmed successful. The Linux test installed the CI RPM, launched the desktop application, and verified the bridge health endpoint.
- Remaining legacy directory names in setup, staging tests, README package instructions, and bridge URLs describe the retained installed layout. Main specs and archived changes are intentionally unchanged.
