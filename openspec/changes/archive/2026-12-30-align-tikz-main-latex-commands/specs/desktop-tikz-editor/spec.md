# Spec Delta

## MODIFIED Requirements

### Requirement: Independent LaTeX and TikZ completion vocabulary
The TikZ code pane SHALL offer case-sensitive prefix completion for commands, environments, and option keys from an MIT-clean layered vocabulary: TikZ/LaTeX baseline plus the shared math catalog, template/code definitions, package/library bundles, `kpsewhich` probes, and **Add CWL** imports. It SHALL preserve literal LaTeX and TikZ-native commands, rank standard LaTeX ahead of compatibility macros, and exclude compound snippet keys, point names, option values, and `#S` macros.

#### Scenario: Complete regular commands and math inside a node
- **WHEN** the user types `\dr`, `\co`, `\begin{tik`, `\begin{gath`, or math commands inside a node such as `\fr`, `\leqs`, `\imp`, `\bar`, `\cancel`, or `\underh`
- **THEN** the corresponding lists include `\draw`, `\coordinate`, `tikzpicture`, `gathered`, `\frac{}{}`, `\leqslant`, `\implies`, `\bar{}`, `\cancel{}`, or `\underhat{}` without invoking TeX compilation or an external network service
- **AND** accepting `\implies`, `\le`, `\varnothing`, or `\bar` inserts the literal LaTeX command (`\implies`, `\le`, `\varnothing`, `\bar{}`) rather than rewriting it to a main-tab canonical alias
- **AND** typing `\pin` or an unknown macro leaves the literal source editable and never invokes the equation picker

#### Scenario: Preserve TikZ-native commands and rank standard LaTeX ahead of compatibility macros
- **WHEN** the user types `\mat` or a shared prefix matching both standard LaTeX commands and MathType/OMML compatibility macros (such as `\under` matching `\underline{}` and `\underhat{}`)
- **THEN** `\matrix` resolves to the TikZ plain command `\matrix` rather than expanding to `\begin{matrix}...\end{matrix}`
- **AND** standard LaTeX commands (`Core` and `Ams`) appear ahead of unloaded CTAN fallback commands and `CompatMacro` entries for equal match quality

#### Scenario: Adapt suggestions to template edits, packages, and user CWL files
- **WHEN** the user adds custom macros/styles or packages/libraries (such as `circuitikz`, `pgfplots`, `tkz-tab`, `positioning`, `decorations.pathmorphing`) to the TikZ template, or opens **Add CWL** to view imported `.cwl` files and add/remove them inline
- **THEN** clicking **Add CWL** replaces the left code editor with an inline `.cwl` manager whose header shows left-aligned **Add** and right-aligned **Save** (text-only buttons) above a list of imported `.cwl` filenames (each with a `trash.svg` remove button) importing atomically into `<config_dir>/cwl/` without bundling GPL `.cwl` files
- **AND** imported `.cwl` symbols immediately become available for completion, removing a `.cwl` file via its trash button drops its suggestions immediately, and installed TeX packages outside built-in bundles are probed asynchronously via `kpsewhich` when available

#### Scenario: Complete only the active TikZ key even after unclosed brackets or commas
- **WHEN** the user types `\draw[thick, da`, `\node[ab`, `\draw[line wi`, or types `,` / presses `Ctrl+Space` inside `\draw[thick,|]` (even when an earlier line has an unclosed `[` before `\draw` or whitespace follows `[` or `,`)
- **THEN** the respective suggestions include `dashed`, `above`, `line width=` or active option keys and acceptance preserves adjacent keys and delimiters
- **AND** a comma inside a braced value does not begin a new key

#### Scenario: Ignore unrelated contexts
- **WHEN** the caret is after `\draw[color=`, inside a point reference, in `% \dr` or inside the optional argument of `\sqrt[3]{x}`
- **THEN** no color values, point names or unrelated TikZ keys appear and comments suppress all suggestions
