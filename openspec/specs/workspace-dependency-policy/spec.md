# workspace-dependency-policy Specification

## Purpose

Defines cross-platform dependency hygiene and audit rules enforced via `cargo-deny` across Linux, macOS, and Windows workspace targets so newly unmaintained, unsound, or wildcard dependencies are caught early in CI.

## Requirements

### Requirement: Cross-platform dependency audit detects newly unmaintained crates
The workspace `cargo-deny` configuration SHALL evaluate `advisories`, `licenses`, `bans`, and `sources` across all workspace members (`eqntide`, `eqntide-editor`, `eqntide-bridge`, `eqntide-cli`, `eqntide-desktop`) and targets (`x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`, `x86_64-apple-darwin`, `aarch64-apple-darwin`), SHALL enable `unmaintained` advisory checking rather than disabling it globally, and SHALL restrict any advisory ignores to explicitly documented transitive exceptions.

#### Scenario: Full workspace cargo-deny check passes without suppressing direct unmaintained crates
- **WHEN** `cargo deny --all-features --workspace --locked check advisories licenses bans sources` is executed
- **THEN** the check MUST pass with zero errors, zero direct unmaintained dependencies (`ttf-parser` and `ab_glyph` absent from the workspace graph), and any ignored advisories MUST be limited to documented transitive upstream dependencies

### Requirement: Wildcard dependency specifications are disallowed
Workspace dependency policy SHALL deny wildcard (`*`) version requirements across all manifests via `bans.wildcards = "deny"`.

#### Scenario: Dependency audit enforces non-wildcard versions
- **WHEN** `cargo deny --all-features --workspace --locked check bans` runs against the workspace manifests
- **THEN** all workspace dependencies MUST use explicit version constraints and the `bans` check MUST succeed with zero wildcard errors

### Requirement: Repository checks reject reversed application and library dependencies
The repository dependency check SHALL enforce acyclic normal and build dependencies: `eqntide` is independent of other workspace packages; editor and bridge libraries depend only on `eqntide`; CLI uses the engine and bridge; desktop uses the engine, editor, and bridge. Libraries SHALL NOT depend on application packages.

#### Scenario: The intended five-package graph passes
- **WHEN** the repository dependency check evaluates the declared workspace package graph
- **THEN** it accepts the engine, editor, bridge, CLI, and desktop with only their permitted workspace dependency edges

#### Scenario: An engine-to-bridge or library-to-application edge fails
- **WHEN** a normal or build dependency makes the engine depend on bridge, makes a library depend on CLI or desktop, or introduces any other prohibited workspace edge
- **THEN** the repository dependency check fails and identifies the offending dependency path

### Requirement: Engine and editor dependency checks exclude application adapters
The repository dependency check SHALL reject CLI argument-parser, HTTP-server, and window/UI dependencies in the normal or build dependency closure of `eqntide` and `eqntide-editor`. The check SHALL run in CI and SHALL evaluate target-specific declarations without relying on an installed graphical environment.

#### Scenario: CLI and HTTP dependencies are introduced through an indirect dependency
- **WHEN** the engine or editor acquires `clap`, `tiny_http`, or a window/UI dependency directly or transitively
- **THEN** the repository dependency check fails with the offending dependency path

#### Scenario: A prohibited dependency is declared only for another platform
- **WHEN** an engine or editor normal/build dependency violates the boundary only under a Windows, Linux, or macOS target condition
- **THEN** the dependency check still reports the violation instead of accepting the graph for the current host alone

#### Scenario: Headless development remains independent of GUI packages
- **WHEN** the engine and editor are checked on a headless development environment
- **THEN** their package build does not compile CLI argument parsing, the HTTP server, or desktop window/UI dependencies
