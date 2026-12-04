# Proposal

## Why

The repository root mixes four host add-ins with Rust crates and documentation, while `scripts/` mixes asset generation, packaging, and installation tools. Grouping these files by responsibility will make their ownership and entry points easier to find without changing application behavior.

## What Changes

- Move `word-template/`, `powerpoint-template/`, `wps-addin/`, and `wps-slides-addin/` into `addins/word/`, `addins/powerpoint/`, `addins/wps-docs/`, and `addins/wps-slides/`.
- Extract the VBA builders' shared Python helpers and dependency files into `addins/shared/`.
- Organize existing scripts under `scripts/assets/`, `scripts/packaging/`, and `scripts/install/`, retaining their filenames and command options.
- Move coding conventions, known issues, the testing guide, and screenshots into `docs/`. Keep `README.md`, `AGENTS.md`, `CLAUDE.md`, `LICENSE`, and `NOTICE` at the root.
- Update source resource lookup, Python imports, test fixtures and commands, CI, documentation links, attribution paths, ignore rules, and repository skill instructions to use the new source paths.
- Preserve installed resource paths, flattened packaged installation scripts, WPS registrations, bridge asset URLs, release filenames, and runtime asset precedence through explicit source-to-package mappings.

Rust crate locations, public APIs, module structure, the test directory layout, and the asset source/generated hierarchy remain outside this change. No version bump, commit, release, or deployment is included.

## Capabilities

### New Capabilities

None. This is a repository layout refactor with no new functional capability.

### Modified Capabilities

None. Existing add-in, bridge security, icon, and release-packaging requirements continue to apply. Set `skip_specs: true` in the change metadata because no spec-level behavior changes; do not introduce a `repository-layout` capability solely to describe file moves. Existing specs may still mention the old source paths; the design records their mapping without changing their behavioral requirements or rewriting archived changes.

## Impact

- Add-in sources and builders, shared VBA compression/FILETIME helpers, and generated `.dotm`/`.ppam` artifacts.
- Asset generation and check tools, native package staging, setup scripts, and NSIS entry points.
- `src/bridge/server/addin_assets.rs` and directly affected tests for source-tree resource lookup.
- Rust/Python/JavaScript test references, `tests/run_all.sh`, and GitHub Actions workflow commands and path filters.
- `README.md`, `NOTICE`, agent instructions, repository skills, moved guides, screenshots, and `.gitignore`.
- Developer commands acquire new repository-relative paths; shipped commands, package identity, registration destinations, and HTTP routes retain their existing contracts. No new dependency is planned.
