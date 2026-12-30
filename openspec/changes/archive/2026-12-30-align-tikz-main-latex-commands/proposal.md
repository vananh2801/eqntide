# Proposal

## Why

The TikZ tab and the main Equation tab currently maintain completely separate, hand-curated LaTeX command lists (`apps/desktop/src/app/tikz/catalog.rs` vs `crates/eqntide/src/catalog/lookup.rs`). As a result, the TikZ tab misses over 230 standard LaTeX math commands that exist on the main tab, the main tab still emits a few non-standard command snippets (`\textstyle{#?}`, `\displaystyle{#?}`, hardcoded `\operatorname{sgn}` / `\hspace{1em}`), and MathType/OMML or optional-package commands authored on the main tab fail to compile when copied into or typed on the TikZ tab.

## What Changes

- **Shared math command catalog with LaTeX origin metadata (`crates/eqntide/src/catalog`)**: Classify every catalog math command by its real LaTeX provenance (`Core`, `Ams`, `CtanPackage(&str)`, `CompatMacro`) and TikZ argument frame shape so both tabs consume one authoritative source of truth without duplicating math inventories.
- **Standard-aligned Main tab snippet fixes without breaking MTEF/OMML/CLI roundtrip**:
  - Replace hardcoded `\operatorname{sgn}` with `\operatorname{#?}` and `\hspace{1em}` with `\hspace{#?}` in command completion.
  - Standardize the 15 non-builtin math function popup keys (`sech`, `csch`, `arccot`, `arcsec`, `arccsc`, `arsinh`, `arcosh`, `artanh`, `arcoth`, `tg`, `ctg`, `cotg`, `cosec`, `sgn`, `lcm`) to `\operatorname{...}` keys and the 2 double-bar popup keys (`doubleoverline`, `doubleunderline`) to `overline{\overline{}}` / `underline{\underline{}}` while preserving permissive legacy parsing.
  - Standardize `\textstyle` and `\displaystyle` completions to `{\textstyle #?}` / `{\displaystyle #?}` (preserving safe insertion inside the Equation Canvas leading-backslash buffer) and switch the `Boxes` full-box palette template from `\enclose{box}{#?}` to standard `\boxed{#?}`.
  - Preserve existing 1-to-1 canonical normalization across MathML, OMML, MTEF, and CLI (`\le`→`\leq`, `\implies`→`\Rightarrow`, `\bar`→`\overline`, etc.) so reverse MTEF/OMML serialization remains deterministic.
- **Aligned, LaTeX-native TikZ tab completion (`apps/desktop/src/app/tikz`)**:
  - Populate TikZ math suggestions directly from the shared catalog (`Core`, `Ams`, `CtanPackage`, and `CompatMacro`), add the missing standard `gathered` environment to TikZ environment suggestions, keep standard LaTeX aliases literal (`\le`, `\implies`, `\bar{}`, `\varnothing`, `\to`, etc.), preserve TikZ-native commands over main-tab environment shortcuts (such as TikZ `\matrix`), and rank standard LaTeX commands ahead of compatibility macros.
- **On-demand, MIT-clean TikZ compatibility preamble injection (`crates/eqntide/src/tikz`)**:
  - Detect used MathType/OMML compatibility macros (such as `\enclose`, `\underdot`–`\underddddot`, `\underhat`, `\underbreve`, `\undercheck`, `\underring`, `\underleftharpoon`, `\underrightharpoon`, `\atopfrac`, `\tsfrac`, `\overaccent`, `\estimates`, `\rectangle`, `\smallcirc`, Latin-identical Greek `\Alpha`–`\omicron`, and font-conflicting symbols) plus lightweight fallbacks for common CTAN-only catalog commands (`\cancel`, `\bcancel`, `\xcancel`, `\prescript`, `\sfrac`, `\overbracket`, `\underbracket`, `\wideparen`, `\undertilde`, `\underaccent`, `\llbracket`, `\rrbracket`, `\iddots`, `\oiint`, `\ointclockwise`, `\ointctrclockwise`, `\varointclockwise`, `\mathscr`, `\degree`) whenever the active document neither loads the corresponding package nor defines the macro itself.
  - Inject only the actually referenced `\providecommand` definitions immediately before `\begin{document}` for both internal TeX compilation (Preview/PNG/SVG/Office) and standalone `.tex` export so exported `.tex` files remain self-contained (e.g., on Overleaf), zero lines are added when unused, and any user `\usepackage{...}` or custom `\newcommand` always takes precedence.

## Capabilities

### New Capabilities
<!-- None — this refines existing capabilities across the shared catalog, TikZ editor, and TikZ compiler. -->

### Modified Capabilities
- `latex-command-standardization`: Align remaining non-standard desktop command/palette snippets (`\operatorname`, `\hspace`, `\textstyle`, `\displaystyle`, full-box palette template) with standard LaTeX while preserving canonical MathML/OMML/MTEF roundtrip behavior and exposing LaTeX-origin metadata for shared catalog consumers.
- `desktop-tikz-editor`: Drive TikZ math completion from the shared catalog (all standard LaTeX `Core`/`Ams` commands, CTAN package commands, and compatibility commands ranked below standard LaTeX) while preserving literal LaTeX command names and TikZ-native commands such as `\matrix`.
- `tikz-compilation`: Add on-demand, selective `\providecommand` compatibility preamble injection for used MathType/OMML and unloaded-package catalog commands across both compilation and standalone `.tex` export without altering documents that do not use them.

## Impact

- **Core crate (`crates/eqntide`)**: `src/catalog/` (command origin & TikZ metadata), `src/tikz/compat.rs` (new on-demand `\providecommand` detector/generator), `src/tikz/template.rs` and `src/tikz/compiler.rs` (shared document composition with selective compat injection).
- **Desktop app (`apps/desktop`)**: `src/commands.rs` (handling `{\textstyle #?}`/`{\displaystyle #?}` and `#?` slots for `\operatorname`/`\hspace`), `src/app/tikz/catalog.rs`, `src/app/tikz/vocab.rs`, `src/app/tikz/vocab/packages.rs`, and `src/app/tikz/export.rs` (shared catalog ingestion, standard-first ranking, and consistent `.tex` export).
- **Specs & Tests**: Cross-catalog parity tests, TeX Live compilation tests for injected compatibility macros, and `.tex` export self-containment tests. No breaking changes to CLI, OMML, or MTEF formats.
