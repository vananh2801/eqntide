# Spec Delta

## ADDED Requirements

### Requirement: Package-aware physics command suggestions
TikZ completion SHALL offer literal LaTeX physics commands with the argument frames of the active package. It SHALL preserve existing user definitions and completion priority. Accepting a suggestion SHALL change only the active token and applicable empty argument frame, without adding drawing templates, loading packages, editing the preamble or triggering compilation.

#### Scenario: Expand existing package vocabulary
- **WHEN** the active template loads `siunitx` and the user requests completion inside a node
- **THEN** `\qty{}{}`, `\unit{}`, `\SI{}{}`, `\si{}` and supported unit commands are reachable without duplicate entries from the shared catalog
- **AND** existing suggestions including `\qtyrange` and `\sisetup` remain available

#### Scenario: Match genuine package forms
- **WHEN** a template uses `physics`, `bm`, `braket` or `mhchem` independently
- **THEN** matching completions include the corresponding `\dv{}{}`, `\divergence`, `\bm{}`, `\Braket{}` and `\ce{}` forms
- **AND** `\braket` has two argument groups with `physics` alone and one with `braket` alone

#### Scenario: Avoid rewriting ambiguous names
- **WHEN** `physics` alone provides `\qty`, or several loaded providers make its argument form ambiguous
- **THEN** completion preserves literal `\qty` without forcing a two-argument SI frame and offers unambiguous alternatives such as `\quantity` or `\SI` when available
- **AND** a user-defined command keeps its own signature and existing filled arguments survive completion

#### Scenario: Keep equation rules local
- **WHEN** a user accepts a physics completion, changes a package in the template or undoes a completion
- **THEN** the list reflects current providers, the user's spelling survives and no Equation normalization, diagram insertion or automatic preview occurs as a result of completing a command

#### Scenario: Imported signatures conflict with a local definition
- **WHEN** a CWL file or package supplies a command with a different signature from a local definition
- **THEN** the code definition wins, followed by the template, imported CWL and package defaults, with one entry for the command

### Requirement: Built-in math packages for TikZ
New and reset TikZ templates SHALL load available alias providers without requiring a separate EqnTide style file. Preview and exported TeX SHALL use the same definitions. The application SHALL preserve customized templates and respect local definitions.

#### Scenario: Times-style text and math in the default template
- **WHEN** the user previews a TikZ fragment or exports standalone TeX with the built-in template
- **THEN** the template loads `tgtermes`, `newtxmath` and `anyfontsize` when available and tolerates missing font packages
- **AND** loading the defaults leaves the saved template file untouched

#### Scenario: Mixed notation with the built-in template
- **WHEN** a node contains `\qty{5}{\metre}`, `\quantity(x)`, `a\div b`, `\divergence F`, `\braket{a}{b}` or `\braket{a|b}`
- **THEN** SI quantities, paired delimiters, division, divergence and both inner product forms are usable together with their packages installed
- **AND** completion offers two arguments for the default measurement command

#### Scenario: Compatibility definitions and optional providers
- **WHEN** a document defines a compatibility command with xparse or loads a native provider
- **THEN** the generated compatibility layer respects that definition
- **AND** a missing optional package does not prevent plain TikZ from compiling
