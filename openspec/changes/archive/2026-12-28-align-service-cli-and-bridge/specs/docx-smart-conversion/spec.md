# Spec Delta

## ADDED Requirements

### Requirement: CLI document conversion aligns with engine service validation and release version identity
The `eqntide-cli` document conversion subcommands SHALL route through the shared engine document conversion service so explicit `--font-size` validation accepts the same `1.0..=200.0` pt range and atomic staging behavior as desktop conversion, and `eqntide-cli --version` SHALL report the full release version identity (including prerelease tag suffixes) across Linux, Windows, and macOS.

#### Scenario: CLI accepts full service font-size bounds and rejects out-of-range sizes
- **WHEN** a user runs `eqntide-cli` document conversion with `--font-size 1` or `--font-size 200` versus `--font-size 0.5` or `--font-size 201`
- **THEN** `1` and `200` succeed using the shared document conversion service, while `0.5` and `201` fail with a validation error matching the engine service bounds

#### Scenario: CLI reports full release version on all platforms
- **WHEN** `eqntide-cli --version` is invoked on Linux, Windows, or macOS from a prerelease or tagged build
- **THEN** the reported version matches the shared engine release version string rather than dropping prerelease suffixes on non-macOS builds
