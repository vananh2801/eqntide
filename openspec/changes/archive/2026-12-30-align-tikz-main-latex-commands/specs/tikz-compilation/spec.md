# Spec Delta

## ADDED Requirements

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
