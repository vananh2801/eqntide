# Design

## Context

See `proposal.md` for motivation and scope. The workspace currently has a core crate at the root, an editor under `crates/`, and a desktop crate under `desktop/`; these locations stay fixed.

Source and installed layouts currently share directory names. `scripts/package_native.py` stages those names, setup scripts resolve resources relative to themselves, and the Rust bridge tries installed add-in directories before development fallbacks. Moving source directories therefore affects Python imports, setup root detection, static asset lookup, tests, and CI even though runtime behavior stays the same.

Both VBA builders import `excel_press.py` and `filetime_compat.py` from `word-template/`. The generated Word and PowerPoint archives are tracked. WPS JavaScript tests live under `tests/wps/`, Python packaging tests under `tests/python/`, and Rust integration tests directly under `tests/`.

## Goals / Non-Goals

**Goals:**

- Make host add-ins, developer tools, and guides discoverable by responsibility.
- Resolve repository inputs from file locations instead of assuming the caller's working directory.
- Keep source-tree and packaged execution working with the same setup script payloads.
- Preserve installed-first asset precedence and static-serving containment checks.
- Retain existing package, add-in registration, and bridge contracts with explicit mappings.

**Non-Goals:**

- Moving crates, reorganizing Rust modules, splitting large files, or relocating test suites.
- Renaming commands, changing options, introducing dependencies, or changing installation destinations.
- Redesigning icon generation or deciding whether tracked `.dotm`/`.ppam` artifacts should remain tracked.
- Adding a functional capability or modifying OpenSpec behavior requirements. This change uses `skip_specs: true`.
- Rewriting archived changes, deleting local build output, or changing ignored local skills.

## Decisions

### 1. Use one source directory per add-in host

| Current source | New source | Packaged destination |
| --- | --- | --- |
| `word-template/` | `addins/word/` | `word-template/` (generated `.dotm` only) |
| `powerpoint-template/` | `addins/powerpoint/` | `powerpoint-template/` (generated `.ppam` only) |
| `wps-addin/` | `addins/wps-docs/` | `wps-addin/` |
| `wps-slides-addin/` | `addins/wps-slides/` | `wps-slides-addin/` |

Keep host-specific builders and `.bas` sources beside their generated artifacts. Move `excel_press.py`, `filetime_compat.py`, `requirements.txt`, and `test-requirements.txt` to `addins/shared/`. Both builders resolve the repository, shared dependencies, icons, and output files using their own locations. Update the test requirements' include path if needed and retain the third-party compression helper's attribution in `NOTICE`.

This removes the PowerPoint builder's dependency on a Word-specific source directory. Keeping the old names as wrapper directories or symlinks would leave duplicate entry points at the root and add platform differences; the repository will use only the new paths.

### 2. Group scripts without renaming files

| New directory | Existing files to move |
| --- | --- |
| `scripts/assets/` | `export_brand_icons.py`, `generate_palette_icons.py`, `palette_svg_builders.py`, `render_icons.py` |
| `scripts/packaging/` | `check_release.py`, `package_native.py`, `installer.nsi` |
| `scripts/install/` | `configure_wps.py`, `install-addin.bat`, `install-addin.ps1`, `install-addin.sh`, `install-bridge-service.sh`, `install-bridge-startup.ps1`, `install-session-addins.py`, `uninstall-addin.bat` |

Developer commands use the new paths, for example `python3 scripts/packaging/check_release.py`. Update cross-directory imports, icon output paths, manifest references, dynamic Python imports in tests, and root calculations. Keep `palette_svg_builders.py` beside its importing generator.

`package_native.py` explicitly copies installation files from `scripts/install/<name>` to packaged `scripts/<name>`. Build-only tools, shared VBA helpers, and source-only directories do not become runtime dependencies. Continue sourcing runtime icons and fonts from the existing `assets/` hierarchy.

Keeping scripts flat would leave the mixed responsibilities unresolved. Moving packaging into a fourth root folder would add a second competing home for developer commands.

### 3. Support both source and installed layouts explicitly

Installation scripts use their own locations to distinguish the source tree (`scripts/install/` and `addins/`) from the existing package tree (`scripts/` and legacy-named resource directories). Select a coherent layout before resolving inputs; do not mix an installed package's scripts with repository add-in sources. Resolve sibling helper invocations, binary discovery, session payload hashing, startup supervisor paths, and service commands consistently for that layout.

Preserve the following external paths and identities:

- Packaged `scripts/<name>` entry points, including `/usr/lib/eqntide/scripts/install-session-addins.py` used by Linux hooks and autostart.
- Word and PowerPoint installation destinations, registry keys, WPS `EqnTide`/`EqnTideSlides` IDs, and versioned `jsaddons` directories.
- Existing staged/installed add-in directory names and release asset filenames.
- User state, bridge token handling, cleanup ownership, and third-party add-in preservation.

A package layout migration would create upgrade and uninstall work unrelated to making the source tree easier to navigate. Explicit staging mappings avoid that expansion.

### 4. Map bridge routes to the new development directories

Keep `/wps-addin/*` and `/wps-slides-addin/*`. Map each route's host to its installed folder name and new source path instead of treating the URL prefix as the repository folder name.

Try the existing executable-adjacent installed resources first, then development locations under the working directory and `CARGO_MANIFEST_DIR`. Retain canonicalization, regular-file checks, hidden/token-file rejection, traversal rejection, and containment within the selected host directory. A build-host repository must not override assets belonging to an installed binary.

Extend existing bridge tests only where needed to cover both host mappings and resource precedence. Preserve the existing negative security cases. Avoid compatibility copies or symlinks of old source folders.

### 5. Consolidate guides while keeping root entry points

| Current path | New path |
| --- | --- |
| `CODING_CONVENTIONS.md` | `docs/CODING_CONVENTIONS.md` |
| `KNOWN_ISSUES.md` | `docs/KNOWN_ISSUES.md` |
| `tests/TESTING.md` | `docs/TESTING.md` |
| `screenshots/` | `docs/screenshots/` |

Keep `README.md`, `AGENTS.md`, `CLAUDE.md`, `LICENSE`, and `NOTICE` at the root. Update their links and current developer commands, relative links inside moved documents, and both repository skills' paths and check commands. Keep `tests/run_all.sh` and all test suites where they are. Update `.gitignore` for relocated builder intermediates while retaining `target/`, `dist/`, and `/skills/` rules.

Do not use a global replacement of old names: installed paths, URLs, registration identities, and tests of those contracts remain valid. Existing main specs also contain old source-path examples; interpret them through this design's mapping without changing their behavior requirements. Preserve main specs and archived changes in this refactor. Audit remaining references by context rather than requiring zero matches.

### 6. Update automation alongside the moves

Adjust all three GitHub Actions workflows, including path filters, builder dependency installation, builder invocations, Python compilation paths, JavaScript syntax checks, NSIS invocation, and release validation. Update test loaders and `tests/wps/package.json` source paths while retaining assertions about installed paths. Adjust PowerShell parsing to scan the new directory.

Rebuild both tracked Office artifacts through their relocated full builders after helper/import changes. Confirm packaged VBA/Ribbon contents against source with the existing Python suite. Check icon generation outputs using existing `--check` modes; update path-dependent manifests or regenerate only when needed. Preserve icon contents, licenses, dimensions, and runtime inclusion rules.

## Risks / Trade-offs

- A stale parent-depth assumption resolves the wrong root -> Exercise relocated tools from the repository root and from an unrelated working directory using absolute script paths.
- Source path replacements leak into installed paths or URLs -> Keep the mapping tables explicit and retain staging/installation contract assertions.
- A repository fallback masks missing installed resources -> Preserve installed-first lookup and cover both host mappings in focused tests.
- Session setup misses changed inputs or invokes old paths -> Validate source and staged payload hashing, helper invocation, startup/service generation, and install/uninstall using isolated test directories.
- Guide links, CI filters, or skill commands retain obsolete source paths -> Audit live references, distinguishing intentional runtime/spec/history strings, and validate workflow YAML and links.
- Windows-specific setup cannot be exercised locally -> Validate parsers and staged payloads where available; report remaining Windows runtime checks and use the existing Windows CI job before merging.
- Rebuilding Office archives changes binary bytes -> Review packaged source/Ribbon structure rather than assuming byte-for-byte reproducibility.

## Migration Plan

1. Move add-ins and shared VBA files, then repair builder paths, asset generator destinations, and Python/JavaScript test loaders.
2. Move scripts; update source/package root detection, staging maps, bridge development lookup, and affected callers together.
3. Move guides and screenshots; repair links, attribution, ignore rules, agent instructions, and repository skills.
4. Update all workflows and the existing test runner to use the new entry points. Audit old path references by context.
5. Rebuild Office artifacts and run the applicable checks listed in `tasks.md`. Keep all implementation tasks unchecked until their changes and verification are complete.

There is no user-data or installed-package migration. If implementation needs rollback, revert the moves and their reference changes together; installed contracts remain compatible throughout the change.
