# Contributing to EqnTide

By submitting original code to EqnTide, you agree to license it under the [GNU GPL version 3 or later](LICENSE) (`GPL-3.0-or-later`). This covers all five Rust workspace packages and the project's own [Office and WPS add-ins](addins/LICENSE), including VBA, JavaScript, shared helpers and build scripts.

Keep upstream licenses and notices intact for reused code, vendored patches, fonts and icons. This includes the MIT header in `addins/shared/excel_press.py`. Identify sources, modifications and terms in [NOTICE](NOTICE). The earlier MIT grants still apply to [native code through v1.17.5](LICENSE-MIT) and [add-ins through v1.18.0](addins/LICENSE-MIT).

See [coding conventions](docs/CODING_CONVENTIONS.md) and [test instructions](docs/TESTING.md). Run `python3 scripts/checks/check_workspace.py` and `cargo deny --all-features --workspace --locked check advisories licenses bans sources` for dependency changes.
