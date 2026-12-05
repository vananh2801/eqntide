# Proposal

## Why

EqnTide has grown from a CLI into a desktop editor, conversion library, and four Office/WPS add-ins, while its root package still owns both the engine and application adapters. This couples editor builds to CLI/HTTP dependencies, makes conversion services depend on bridge DTOs, and spreads source-layout assumptions through assets, tests, and packaging.

## What Changes

- Establish a five-package workspace: engine `eqntide`, structural editor `eqntide-editor`, HTTP/session adapter `eqntide-bridge`, and applications `eqntide-cli` and `eqntide-desktop`.
- Move applications under `apps/`, libraries under `crates/`, and make the root manifest workspace-only. Keep CLI as the default member for headless development.
- Give the engine transport-independent conversion requests, results, and errors. Move HTTP DTOs, status mapping, and add-in temporary artifact ownership into the bridge.
- **BREAKING**: Redesign Rust APIs and remove obsolete namespaces and wrappers as needed. The user confirmed there are no external Rust API consumers; compatibility facades are unnecessary. Update all repository callers, tests, and documentation together.
- Centralize package versions and shared dependencies through workspace inheritance, and make packaging resolve and validate inherited versions across all five members.
- Enforce package dependency boundaries and retain full-workspace dependency auditing.
- Split oversized engine and desktop modules by responsibility; clarify LaTeX/catalog boundaries, desktop events, batch worker I/O, settings, and shared application paths.
- Modularize WPS scripts while preserving Ribbon globals and deterministic loading. Retain the current VBA project/module structure and improve builders, shared helpers, and tests within that constraint.
- Migrate integration tests, asset references, CI, release/install tooling, documentation, and repository skills alongside the affected stages.
- Preserve CLI behavior, HTTP wire contracts, conversion results, settings and data locations, batch worker isolation, security bounds, and installed package contents.

## Capabilities

### New Capabilities

None. Runtime capabilities remain unchanged; the architectural restructuring is specified in the design and implementation tasks.

### Modified Capabilities

- `workspace-dependency-policy`: Extend audit coverage to the five-package workspace and enforce application/library dependency boundaries with an automated repository check.
- `release-packaging`: Resolve and validate a single inherited workspace version from a workspace-only root, while retaining existing release labels, artifact names, and distribution contracts.

These deltas describe observable dependency-check and packaging behavior. Existing conversion, editor, bridge security, communication bounds, and settings specifications remain regression contracts rather than being rewritten to describe file moves.

## Impact

- Rust: root manifests and lockfile, `src/`, `desktop/`, `crates/eqntide-editor/`, new application/library package locations, and all affected Rust imports and tests.
- Integration: WPS script entry points and test loaders; Word/PowerPoint builders and shared Python helpers. VBA module identity, Ribbon callbacks, and binary project topology remain unchanged.
- Tooling: compile-time asset paths, bridge runtime resource discovery, package version readers, native build/install scripts, Windows resources, test runners, dependency policy, and GitHub workflows.
- Documentation: README, architecture/testing guides, agent instructions, and repository precommit/release skills.
- Delivery: one OpenSpec change with sequential, independently verifiable milestones. Planning does not implement, bump versions, tag, publish, or install anything.
