# Design

## Context

See `proposal.md` for motivation and scope. Currently:
- `crates/eqntide/src/catalog/lookup.rs` defines the canonical equation catalog (`SYMBOLS`, `ENTRIES`, `PALETTE`, `COMMANDS`, `CONTEXTUAL_COMMANDS`) consumed by the main Equation Canvas, `LaTeX source` box, MathML parser, OMML/MTEF encoders, and CLI.
- `apps/desktop/src/app/tikz/catalog.rs` defines a separate, hand-maintained `COMMANDS` slice (~127 entries, of which ~90 are math) plus a small `MATH_PACKAGES` bundle in `apps/desktop/src/app/tikz/vocab/packages.rs`.
- `crates/eqntide/src/tikz/template.rs::compose_tex_document` wraps TikZ snippets into `DEFAULT_TIKZ_TEMPLATE` (`amsmath,amssymb`, `tikz`, `calc,angles,quotes,arrows.meta`) and is shared by both `crates/eqntide/src/tikz/compiler.rs::compile_tex` and `apps/desktop/src/app/tikz/export.rs`.
- The main equation pipeline intentionally canonicalizes standard aliases (e.g., `\le`→`\leq`, `\implies`→`\Rightarrow`, `\bar`→`\overline`) into one MathML/OMML/MTEF representation so reverse serialization is deterministic across Desktop, Office, and CLI.

## Goals / Non-Goals

**Goals:**
- Single source of truth for math commands across Main and TikZ tabs with explicit LaTeX provenance (`Core`, `Ams`, `CtanPackage`, `CompatMacro`) and TikZ argument-frame metadata.
- Standard-aligned completion snippets in Main (`\operatorname{#?}`, `\hspace{#?}`, `\boxed{#?}`, `{\textstyle #?}`, `{\displaystyle #?}`) without changing MathML/OMML/MTEF/CLI canonicalization.
- Complete, literal, standard-first math completion in TikZ (including Core, AMS, CTAN, and compatibility commands) while preserving TikZ-native commands (`\matrix`, `\draw`, etc.).
- Zero-config, self-contained compilation and `.tex` export for MathType/OMML and unloaded-package math commands via selective `\providecommand` injection before `\begin{document}`.

**Non-Goals:**
- Splitting MTEF/OMML/MathML representations for equivalent standard aliases (`\le` vs `\leq`, `\implies` vs `\Rightarrow`, `\bar` vs `\overline`) in the equation engine or CLI.
- Shipping an external `.sty` file that users must install into their TeX tree or copy alongside exported `.tex` files.
- Adding heavy or font-overriding CTAN packages (`MnSymbol`, `mathabx`, `fdsymbol`, `txfonts`) to `DEFAULT_TIKZ_TEMPLATE`.

## Decisions

### 1. Shared Math Catalog Metadata in `crates/eqntide/src/catalog`

Add a lightweight, `const`-friendly metadata table/iterator exposed from `eqntide::catalog` (e.g. `MathCommandMeta` / `TIKZ_MATH_COMMANDS`) derived from the same `catalog!` inventory in `crates/eqntide/src/catalog/lookup.rs`:

```text
  eqntide::catalog (single inventory)
    |-- LatexOrigin:
    |     Core
    |     Ams                      (amsmath / amssymb)
    |     CtanPackage(&'static str) (cancel, mathtools, xfrac, mathrsfs, stmaryrd,
    |                                esint, yhmath, mathdots, accents, gensymb)
    |     CompatMacro              (MathType/OMML-only + font-conflicting symbols)
    |-- tikz_suffix: Option<&'static str>  (None, Some("{}"), Some("{}{}"), Some("{}{}{}"))
    |-- tikz_exposed: bool         (false for main-only compound keys like `int_{}^{}`,
                                    `left( \right)`, environment shortcuts `matrix`/`cases`,
                                    and Latin-identical Greek `\Alpha`..`\omicron` if omitted)
```

**Why**:
- Guarantees every new symbol or math command added to `eqntide::catalog` is classified once and automatically available to TikZ completion with a compile-time/unit-test parity check.
- Keeps TikZ math completion literal: each pure control-word entry (`\le`, `\implies`, `\varnothing`, `\bar{}`, `\to`, etc.) emits its own LaTeX name + `tikz_suffix`, independent of Main's canonicalization recipe (`\overline{#?}`, `\Rightarrow`, etc.).
- Avoids collisions with TikZ-native commands: main-tab environment shortcut entries (`matrix`, `pmatrix`, `bmatrix`, `vmatrix`, `Vmatrix`, `Bmatrix`, `cases`, `aligned`, `system`, `systembracket`) and compound template keys (`sqrt[]{}`, `left( \right)`, `int_{}^{}`, `mathbb{R}`) are excluded from TikZ's command list because TikZ already has `\begin{...}` environment completion and its own `\matrix` path command.

**Alternatives considered**:
- *Keep two separate lists + parity test*: Still duplicates ~350 entries and requires double maintenance.
- *Read `COMMANDS` directly in TikZ without provenance*: Would leak main-tab alias rewrites (`\bar`→`\overline`), compound keys (`int_{}^{}`), and `\matrix` collisions into TikZ, and could not rank standard LaTeX ahead of compatibility macros.

### 2. Main Tab Snippet Fixes & Scoped Style Declaration Handling

Update only the genuinely non-standard completion recipes in `crates/eqntide/src/catalog/lookup.rs`:
- `("operatorname", ..., "\\operatorname{#?}")` (was `\\operatorname{sgn}`)
- `("hspace", ..., "\\hspace{#?}")` (was `\\hspace{1em}`)
- Non-builtin function popup entries (`sech`, `csch`, `arccot`, `arcsec`, `arccsc`, `arsinh`, `arcosh`, `artanh`, `arcoth`, `tg`, `ctg`, `cotg`, `cosec`, `sgn`, `lcm`) → `("operatorname{<fn>}", ..., "\\operatorname{<fn>}")`, and double-bar popup entries (`doubleoverline`, `doubleunderline`) → `("overline{\\overline{}}", ..., "\\overline{\\overline{#?}}")` / `("underline{\\underline{}}", ..., "\\underline{\\underline{#?}}")` (matching existing compound keys like `mathbb{R}` and `overset{}{\overline{}}` while keeping permissive parser support for legacy `\doubleoverline`/`\doubleunderline`).
- `Boxes` palette full-box entry (`("box", "Boxes", "Full box", "\\boxed{#?}")`, matching existing `tooltip_source` mapping)
- `("textstyle", ..., "{\\textstyle #?}")` and `("displaystyle", ..., "{\\displaystyle #?}")`

**Canvas leading-backslash buffer handling (`apps/desktop/src/commands.rs`)**:
- In `LaTeX source`, replacing `\tex` with `{\textstyle }` replaces starting at `start_byte` (the `\`), producing `{\textstyle }` directly with caret after `\textstyle `.
- In the Equation Canvas inline `\` buffer (`implicit_leading_backslash = true`), the canvas owns an implicit leading `\` outside `Input.name`. When a snippet begins with `{` (specifically `{\textstyle #?}` / `{\displaystyle #?}`), `expand_snippet` / canvas acceptance must handle the scoped declaration cleanly (either allowing the canvas buffer to submit `{\textstyle ...}` without double-prefixing `\` when `name` starts with `{`, or keeping canvas command buffer parsing aware of leading `{`). Validation (`apps/desktop/src/commands/validation.rs`) already recognizes `STYLE_DECLARATIONS` (`textstyle`, `displaystyle`); verify both `{\textstyle x}` and legacy `\textstyle{x}` continue to validate and require non-empty content.

### 3. TikZ Completion Layering & Ranking (`apps/desktop/src/app/tikz`)

In `apps/desktop/src/app/tikz/catalog.rs` and `vocab.rs`:
- Split static baseline into:
  1. **TikZ & LaTeX document/text baseline** (`\draw`, `\node`, `\path`, `\matrix`, `\begin`, `\end`, `\textbf`, `\textit`, `\textrm`, `\emph`, `\mathsf`, `\documentclass`, `\usepackage`, `\newcommand`, ..., plus `gathered` in `ENVIRONMENTS` for parity with the main catalog's `begin{gathered}`).
  2. **Shared math catalog slice** built once (`OnceLock<Vec<TikzCompletionItem>>`) from `eqntide::catalog`:
     - Tier A (standard): `Core` and `Ams` commands (plus `CtanPackage` commands whose package is actively loaded in template/code).
     - Tier B (fallback / compat): unloaded `CtanPackage` commands and `CompatMacro` entries.
- Add a lightweight priority tier (e.g., `CompletionPriority` or preserving ordered buckets during candidate merge) so that for identical match quality (exact match > prefix match), **TikZ/user/loaded-package & standard LaTeX (`Core`/`Ams`) rank strictly ahead of unloaded CTAN fallbacks and `CompatMacro` entries** (e.g., `\underline{}` before `\underhat{}`).
- Deduplicate by `match_text` with TikZ-native and user-defined items winning over shared math entries (so `\matrix` stays plain TikZ `\matrix`).

### 4. On-Demand Selective `\providecommand` Injection (`crates/eqntide/src/tikz/compat.rs`)

Add a dedicated, MIT-clean module `crates/eqntide/src/tikz/compat.rs` invoked inside `compose_tex_document` (or a sibling `compose_tex_document_with_compat` used by both `compile_tex` and `export_tikz_to(Tex)`):

```text
  composed = wrap(code, template)
       |
       v
  1. Scan non-comment preamble (before \begin{document}):
       - collect loaded packages (\usepackage / \RequirePackage)
       - collect user-defined macros (\newcommand, \renewcommand, \providecommand,
         \DeclareMathOperator, \def, \edef, \gdef, \xdef, \let)
  2. Scan non-comment body (after \begin{document}, or whole doc if no marker):
       - collect referenced \controlwords (plus \enclose{...} notation tokens if needed)
  3. Filter registry of compat/fallback definitions:
       keep macro M iff:
         M is referenced in body
         AND M is NOT defined by user in preamble/body
         AND M's native CTAN package (if any) is NOT already loaded
  4. If filtered set is empty:
       return `composed` byte-for-byte unchanged
     Else:
       insert a compact block immediately before `\begin{document}`:
         % EqnTide LaTeX compatibility definitions
         \providecommand{\foo}...
```

**Macro implementation guidelines (MIT-clean, pdflatex + xelatex + lualatex compatible)**:
- Rely strictly on `amsmath`, `amssymb`, and `tikz` (all present in `DEFAULT_TIKZ_TEMPLATE`); for standalone `\documentclass` documents that do not load `tikz`, avoid TikZ-only helpers unless `tikz` is loaded, or use pure LaTeX/amsmath definitions wherever possible.
- Group definitions cleanly:
  - **Group 4c (MathType/OMML-only)**:
    - `\atopfrac[2]` → `\genfrac{}{}{0pt}{}{#1}{#2}`
    - `\tsfrac[2]` → `{\scriptstyle #1/#2}` (or clean raised/lowered script bevel fraction using TeX boxes)
    - `\overaccent[2]` → `\overset{#1}{#2}`
    - `\estimates` → `\mathrel{\widehat{=}}`
    - `\rectangle` → inline `\tikz` rectangle scaled to `1.1ex × 0.7ex` (with pure-TeX `\fbox` fallback if `tikz` isn't loaded)
    - `\smallcirc` → `\circ`
    - Under-accents (`\underdot`, `\underddot`, `\underdddot`, `\underddddot`, `\underbreve`, `\undercheck`, `\underhat`, `\underring`, `\underleftharpoon`, `\underrightharpoon`) → `\underset{\scriptscriptstyle ...}{#1}` using standard `amsmath`/`amssymb` glyphs (`\cdot`, `\ddot{}`, `\smile`, `\check{}`, `\hat{}`, `\circ`, `\leftharpoonup`, `\rightharpoonup`)
    - `\enclose[2]` → lightweight token dispatcher handling `box`, `roundedbox`, `longdiv`, `circle`, `horizontalstrike`, `verticalstrike`, `updiagonalstrike`, `downdiagonalstrike`, `top`/`bottom`/`left`/`right` border combinations, `actuarial`, and `phasorangle` via `\tikz[baseline=(eqntide@n.base)]` (emitting one compact helper macro only when `\enclose` is actually used).
  - **Group 4b (Latin-identical Greek, compile-only compat when pasted from Main)**:
    - `\Alpha`→`\mathrm{A}`, `\Beta`→`\mathrm{B}`, `\Chi`→`\mathrm{X}`, `\Epsilon`→`\mathrm{E}`, `\Eta`→`\mathrm{H}`, `\Iota`→`\mathrm{I}`, `\Kappa`→`\mathrm{K}`, `\Mu`→`\mathrm{M}`, `\Nu`→`\mathrm{N}`, `\Omicron`→`\mathrm{O}`, `\Rho`→`\mathrm{P}`, `\Tau`→`\mathrm{T}`, `\Zeta`→`\mathrm{Z}`, `\omicron`→`o`.
  - **Group 3b (font-conflicting / unicode-math-only symbols)**:
    - `\dprime` (`''`), `\trprime` (`'''`), `\nsubset` (`\not\subset`), `\notni` (`\not\ni`), `\overparen`/`\underparen`/`\overgroup`/`\undergroup`, `\overleftharpoon`/`\overrightharpoon`, `\neswarrow`/`\nwsearrow`, `\parallelogram`, `\lambdabar`, `\oiiint`, `\Digamma`, `\carriagereturn`.
  - **Group 3a (lightweight unloaded-CTAN fallbacks — skipped automatically when the real CTAN package is loaded)**:
    - `cancel`: `\cancel`, `\bcancel`, `\xcancel` (via compact `\tikz` diagonal/cross stroke)
    - `mathtools`: `\prescript[3]` (`{}_{#2}^{#1}#3`), `\overbracket[1]`, `\underbracket[1]`
    - `xfrac`: `\sfrac[2]` (compact diagonal bevel fraction)
    - `stmaryrd`: `\llbracket` (`[\![`), `\rrbracket` (`]\!]`)
    - `yhmath`: `\wideparen[1]` (compact `\tikz` arc or `\overset{\frown}`)
    - `accents`: `\underaccent[2]` (`\underset{#1}{#2}`), `\undertilde[1]` (`\underset{\sim}{#1}`)
    - `mathdots`: `\iddots` (compact raised dots via `\reflectbox`/`\mathinner`)
    - `esint`: `\oiint`, `\ointclockwise`, `\ointctrclockwise`, `\varointclockwise`
    - `mathrsfs`: `\mathscr[1]` (`\mathcal{#1}` fallback when `mathrsfs` is absent)
    - `gensymb`: `\degree` (`^\circ`)

**Why inline selective `\providecommand` for both compile and `.tex` export (rather than writing a separate `.sty` file)**:
- Guarantees 100% parity between Preview/PNG/SVG and exported `.tex` (identical line behavior and identical output).
- Exported `.tex` files compile out of the box on Overleaf or any collaborator's TeX Live/MiKTeX without shipping a companion `.sty` file.
- Zero compilation overhead when no compat/unloaded-package command is used.

## Risks / Trade-offs

- **Risk: TeX engine differences (`pdflatex` vs `xelatex` vs `lualatex`) for injected macros** → Mitigation: restrict all `\providecommand` bodies to standard LaTeX2e / `amsmath` / `amssymb` / `tikz` primitives and test compilation across available engines (at minimum `pdflatex` in automated tests when installed).
- **Risk: False-positive macro detection inside `\verb|...|`, comments, or custom `\newcommand` definitions** → Mitigation: reuse comment-stripping logic (ignoring `%` except escaped `\%`), scan preamble definitions (`\newcommand`, `\renewcommand`, `\providecommand`, `\def`, `\DeclareMathOperator`, `\let`) to skip user-defined macros, and always emit `\providecommand` (never `\renewcommand`) so any undetected pre-existing definition still wins safely.
- **Risk: Line numbers in TeX error logs shift when compat definitions are injected** → Mitigation: inject zero lines for ordinary TikZ documents; when injected, keep most definitions single-line and compact so preamble growth is small and predictable.
- **Risk: Changing `\textstyle`/`\displaystyle`/`\operatorname`/`\hspace` snippets could break existing desktop completion unit tests** → Mitigation: update affected command completion and canvas tests explicitly, verifying both `LaTeX source` and Equation Canvas inline `\` input paths.
- **Risk: TikZ completion popup clutter from ~320+ math commands** → Mitigation: preserve case-sensitive prefix matching, exact-match-first ordering, and tier priority so TikZ commands and standard LaTeX (`Core`/`Ams`) always surface ahead of `CompatMacro` entries.
