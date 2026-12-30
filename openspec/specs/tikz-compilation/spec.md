# tikz-compilation Specification

## Purpose

Compiles TikZ diagrams locally using an installed TeX Live or MiKTeX distribution, produces high-DPI PNG (and optional SVG) images preserving 1:1 physical dimensions, manages a customizable `tikz_template.tex` preamble file, and embeds/extracts full TikZ source metadata inside PNG `iTXt` chunks.

## Requirements

### Requirement: Local TeX compilation with safety bounds
EqnTide SHALL compile TikZ using a local TeX engine (`pdflatex` default, `xelatex`, `lualatex`) in an isolated temp directory with `--no-shell-escape`, `-interaction=nonstopmode`, `-halt-on-error`, `openin_any=p`, `openout_any=p`, LuaLaTeX `--safer`, and `CREATE_NO_WINDOW` on Windows. Compilation SHALL enforce timeout and cooperative cancellation, cleaning temp files afterward, and post-processor failures SHALL preserve only the failing tool's diagnostics.

#### Scenario: Successful pdflatex compilation to PNG
- **WHEN** a user compiles valid `\begin{tikzpicture}\draw (0,0) -- (2,0);\end{tikzpicture}` with the default `pdflatex` engine at `300` DPI
- **THEN** EqnTide compiles the document in an isolated temporary directory, rasterizes the resulting page to a transparent PNG at 300 DPI, computes its physical `width_pt` and `height_pt` from the rendered pixels and DPI, and cleans up temporary files

#### Scenario: Shell escape is disabled
- **WHEN** TikZ input attempts to execute an external command via `\write18`
- **THEN** EqnTide runs the TeX engine with `--no-shell-escape` so no external command is executed

#### Scenario: Compile error returns structured diagnostics
- **WHEN** TikZ input contains an undefined control sequence or syntax error
- **THEN** compilation fails cleanly without hanging, returning a concise error summary and the compiler log

### Requirement: Customizable default tikz_template.tex and smart document wrapping
EqnTide SHALL persist a customizable default `tikz_template.tex` file in the user configuration directory containing a `{{TIKZ_CODE}}` placeholder, and SHALL support resetting it to the built-in default. When compiling a TikZ snippet, EqnTide SHALL substitute `{{TIKZ_CODE}}` into the active template unless the input already begins with `\documentclass`, in which case EqnTide SHALL compile the input as a complete LaTeX document.

#### Scenario: Snippet wrapped in user template
- **WHEN** a user adds `\usepackage{tkz-euclide}` to `tikz_template.tex` and compiles `\begin{tikzpicture}...\end{tikzpicture}`
- **THEN** the generated `.tex` file includes `\usepackage{tkz-euclide}` and compiles with that package loaded

#### Scenario: Complete LaTeX document compiled directly
- **WHEN** input starts with `\documentclass`
- **THEN** EqnTide compiles the document directly without wrapping it a second time in `tikz_template.tex`

### Requirement: Lossless TikZ metadata embedded inside PNG images
Every TikZ PNG produced for insertion or standalone export SHALL embed a UTF-8 JSON metadata payload inside a standard PNG `iTXt` chunk with keyword `EqnTideTikZ` containing format version, TikZ `code`, active `template`, `engine`, `dpi`, and `background`. Readers SHALL extract this payload directly from PNG bytes or from Base64 PNG parts inside Word Flat OPC XML, while safely ignoring malformed, oversized, or non-TikZ PNGs.

#### Scenario: Round-trip PNG iTXt metadata
- **WHEN** a TikZ PNG is generated with UTF-8 Vietnamese labels and a custom template
- **THEN** reading the resulting PNG bytes extracts the exact `code`, `template`, `engine`, `dpi`, and `background` fields losslessly

#### Scenario: Ordinary PNG without TikZ metadata
- **WHEN** a normal PNG image without an `EqnTideTikZ` chunk is inspected
- **THEN** extraction returns none without error

### Requirement: Optional SVG export and TikZ block span analysis
EqnTide SHALL export standalone pure-vector SVG via native LaTeX DVI/XDV (`pgfsys-dvisvgm.def`) and `dvisvgm --no-fonts --exact-bbox`, falling back to PDF + `pdftocairo -svg` if `dvisvgm` is unavailable or fails. EqnTide SHALL also provide a TikZ span analyzer locating `\begin{tikzpicture}...\end{tikzpicture}` and full document blocks with exact UTF-16 offsets and the enclosing span index.

#### Scenario: Native DVI/XDV compilation produces pure-vector SVG
- **WHEN** a user exports a TikZ diagram (including TikZ `patterns` or Unicode labels) as SVG with TeX and `dvisvgm` installed
- **THEN** EqnTide compiles to DVI/XDV using `pgfsys-dvisvgm.def` and runs `dvisvgm --no-fonts --exact-bbox` without requiring Ghostscript `< 10.01` or `mutool`, producing pure-vector SVG output without embedded PNG bitmaps

#### Scenario: Locate multiple TikZ blocks with UTF-16 offsets
- **WHEN** document text containing Unicode characters and two `\begin{tikzpicture}...\end{tikzpicture}` blocks is analyzed
- **THEN** the analyzer returns both spans with exact UTF-16 bounds and identifies the span containing the caret when provided

### Requirement: On-demand LaTeX compatibility preamble injection
When composing TeX for TikZ compilation or standalone `.tex` export, EqnTide SHALL detect non-comment references to MathType/OMML compatibility commands and unloaded optional-package catalog commands. It SHALL inject only the minimal MIT-clean `\providecommand` definitions for referenced commands not already provided by loaded packages or user macros, immediately before `\begin{document}`, leaving documents untouched when none apply.

#### Scenario: Plain TikZ and standard LaTeX documents stay completely unmodified
- **WHEN** a TikZ figure uses only TikZ drawing commands and standard `amsmath`/`amssymb` math (such as `\frac`, `\leqslant`, `\implies`, `\alpha`)
- **THEN** neither TeX compilation nor standalone `.tex` export injects any compatibility definitions, leaving the composed TeX document identical to the wrapped template

#### Scenario: MathType/OMML compatibility and unloaded-package commands compile and export self-contained
- **WHEN** a TikZ figure uses `\enclose{longdiv}{144}`, `\underhat{x}`, `\estimates`, `\cancel{x}`, or `\prescript{a}{b}{X}` with the default TikZ template (which loads only `amsmath`, `amssymb`, and `tikz`)
- **THEN** compilation succeeds across supported TeX engines without requiring extra installed `.sty` files
- **AND** standalone `.tex` export embeds the exact same minimal `\providecommand` definitions before `\begin{document}` so the exported `.tex` file compiles standalone on external TeX environments such as Overleaf

#### Scenario: User-loaded packages and custom macro definitions take precedence
- **WHEN** the active TikZ template or full document already loads `\usepackage{cancel}` or defines `\newcommand{\estimates}{...}` / `\def\underhat#1{...}`
- **THEN** EqnTide omits redundant compatibility definitions for those commands (and uses `\providecommand` for any remaining injected commands) so the loaded CTAN package or user macro is never overridden and never triggers a redefinition error

#### Scenario: Commented-out commands do not trigger injection
- **WHEN** a compatibility macro name appears only inside a TeX comment (`% \underhat{x}`)
- **THEN** EqnTide does not inject a compatibility definition for that command
