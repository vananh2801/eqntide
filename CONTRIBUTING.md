# Contributing to EqnTide

By submitting your work, you agree to license it under the terms of the component you change.

- The five Rust workspace packages and other new first-party files use the [GNU GPL version 3 or later](LICENSE) (`GPL-3.0-or-later`) unless explicitly marked otherwise.
- EqnTide's Word, PowerPoint and WPS add-ins, including shared helpers and builders under `addins/`, use [MIT](addins/LICENSE).
- For a change spanning both, apply each component's terms to its part. Keep GPL-only implementation code out of MIT add-ins. Use the bridge API for native functionality.

Preserve copyright and license notices for reused code, vendored patches, fonts and icons. Identify upstream sources, modifications and terms in [NOTICE](NOTICE). The [original MIT grant](LICENSE-MIT) covers material previously distributed under MIT through v1.17.5.

See [coding conventions](docs/CODING_CONVENTIONS.md) and [test instructions](docs/TESTING.md). Run `python3 scripts/checks/check_workspace.py` and `cargo deny --all-features --workspace --locked check advisories licenses bans sources` for dependency changes.
