# Design

## Context

The equation engine parses LaTeX into MathML-shaped `MathNode` trees. `parse_latex_with_scopes` also tracks source ranges used for partial edits. OMML decoding produces a tree without original LaTeX. MathType and EMF can carry a verified TeX Input Language record in MTEF. The renderer consumes the same tree with display-specific notation applied separately.

The TikZ editor already combines shared commands with `siunitx` and `physics` package bundles. Its local TeX environment can assign different meanings to names used in the Equation editor. See the proposal for the user workflows.

## Goals / Non-Goals

Keep each supported expression editable after source loss. Make new syntax deterministic across desktop, bridge, CLI document conversion and batch services. Deliver school-level notation before advanced forms.

Outside scope are executing user macros, implementing complete packages, doing calculations or dimensional analysis, introducing private Word metadata, recovering math from arbitrary drawing paths and adding diagram templates or changing TeX engine execution.

## Decisions

### 1. Parse a documented subset in the native engine

Register equation commands once in `catalog!`. Generate `COMMANDS` and `COMMAND_METADATA` from the same entries, including alternate package signatures needed by TikZ. Keep context-only unit symbols and prefixes together so the parser and suggestions share their spellings.

Use `Scanner::native` for ordinary and package commands. Factor out only argument grammars such as numeric measurements, unit factors, differential operators, paired delimiters and isotope scripts. Reuse the cursor, depth checks, source spans and ordinary `MathNode` structures. Neither the parser nor the editor needs a subject classification step. Scope unit names to unit arguments. A unit token may share its spelling with a mathematical command. A global text replacement could change unrelated terms or lose the original source span.

Use separate fixtures for each LaTeX provider. TeX is a reference during development. Running TeX at conversion time would add a dependency and give a picture without the editable structure needed for Office.

### 2. Keep command meanings local to their context

| Equation input | Interpretation |
| --- | --- |
| `\qty{value}{unit}`, `\SI{value}{unit}` | Quantity, with optional supported formatting keys |
| `\quantity(...)` | Balanced, scalable parentheses |
| `\div`, `\divergence` | Existing division symbol and explicit divergence respectively |
| `\braket`, `\Braket` | Physics pair or single braket group, split bars at the top level only |
| `\ce{...}` | Restricted isotope and reaction grammar, including upright element symbols, coefficients, plus and forward arrow |

In Equation mode a single group with top-level bars selects the braket spelling. Otherwise require the second physics argument. Never infer a package from a nearby variable or a user's last TikZ template. Reject unsupported options and ambiguous forms with an actionable alternative. Keep standard, AMS and existing `\prescript` behavior covered by regression tests.

### 3. Lower each expression to ordinary editable structures

- Parse numbers as digit sequences. Keep trailing zeros, exponent signs and compact uncertainties. Default to decimal point for the reference profile and support explicit `output-decimal-marker={,}` for a zero-space comma. Accept comma input as a decimal within a number. Keep ordinary `3{,}14` unchanged. Scope options to a single invocation.
- Cover base units and the derived units in `physics-notation`. Include named and literal pico, nano, micro, milli, centi, deci, kilo, mega and giga prefixes. Distinguish `m` from `M`, and a whole unit such as `min` from a sequence of prefixes. Normalize named `\per`, `\squared`, `\cubed`, explicit powers and literal unit products. Use upright symbols, thin math spaces and real script nodes. Keep explicit slash notation and honor `per-mode=symbol`. Use reciprocal powers for named denominators by default.
- Use fractions for derivatives, genuine accents and font variants for vectors, operator tokens for field operators and paired delimiters for Dirac notation. Use left scripts for nuclides. Compare large and small forms with the relevant package. A single text run or an opaque image would lose individual editing positions.
- Keep original source spans on complete package expressions. Generated children have no invented source offsets. Edits invalidate affected spans and retain unrelated groups when alignment succeeds.

### 4. Normalize aliases in verified equation source

Use a bounded command scanner and the shared alias table for both existing and new equation commands. Reuse the equation parser for aliases with structured arguments. Verify the original against the equation tree before rewriting and verify any changed result again. Keep unrelated groups, distinct commands, escaped characters and literal text. Apply this rule to committed editor source, bridge and conversion output, and MTEF records including those from older documents. Leave drafts and TikZ source untouched.

Use `mtef::select_tex_source` for bounded, storable ASCII that verifies against the current tree. When source is stale, missing or contains non-storable text, serialize the current tree and verify any replacement before embedding. Preserve Vietnamese text in the body independently. Keep OMML free of source metadata. Use standard or AMS LaTeX where possible and retain existing necessary extensions for structures such as prescripts. Document required packages separately for original source and canonical output.

Audit `service/snippet.rs`, `render/emf.rs`, standalone export, Flat OPC and DOCX packaging. Today some paths can create an EMF without MTEF. For supported physics exports, prepare the MTEF once and require successful embedding before reporting an editable result. Reuse those bytes for the paired OLE and preview. Preserve generic rendering APIs for unrelated images. Apply display projections only to drawing. Avoid changing public formats or inventing a new picture decoder.

### 5. Keep authoring surfaces consistent

Reuse command metadata for source and canvas completion, including unit context and optional derivative order. Keep physics input in the editors and leave the palette, personal pins and shortcut assignments unchanged.

In TikZ, merge shared names with `apps/desktop/src/app/tikz/vocab/packages.rs` at completion time. Prefer the user's definition and the active provider's literal frame. Suppress duplicate suggestions and avoid guessing a signature when providers compete. Load installed math and science providers in the built-in template with file guards. Use `\qty` for SI measurements, `\quantity` for delimiters, `\div` for division and `\divergence` for the field operator. Support both braket signatures. Use guarded `tgtermes`, `newtxmath` and `anyfontsize` defaults for Times-style text and math. Keep mathabx and unicode-math opt-in. Embed the template in the binary and continue to compose previews and portable TeX exports through the same compatibility layer. Honor package and user declarations, including xparse. Keep previously customized templates and full documents under user control.

Route typed and pasted LaTeX through the same canvas insertion transaction. Serialize ordinary nodes by the existing tree serializer. Bind command expansions to stable editor node IDs so the same expression can contain normalized ordinary nodes and verified source for a measurement or derivative. Revalidate combined source after edits. Keep ordinary EMF vector fallback for math outside the supported editable set. Require MTEF for editable conversions and never substitute a picture for a paired object.

Expose package origins, argument frames and Equation recipes through the core catalog. Include case-sensitive aliases in both Equation popups. Accept the selected spelling verbatim and canonicalize only committed or exported source. Keep unit aliases inside measurement slots. Keep distinct argument forms reachable. Translate labels in the shipped locale catalogs. Resolve TikZ signatures from code, template, imported CWL and package defaults in that order for name collisions.

### 6. Verify each form before advertising support

For each documented positive case, store a reference input, provider version, options, expected structures and appearance. Compile trusted examples separately with the relevant installed packages, including `mhchem` version 4 syntax. Check the rendered output against the reference for spacing, style and placement without requiring identical font pixels. Keep normal offline tests independent of TeX. Missing tools leave reference checks outstanding.

For each case use four starting representations and three other destinations per start. Decode each destination independently, then convert back. Include external Word and MathType samples alongside generated fixtures. Strip source comments in a second pass, keep MTEF intact in EMF, and compare the underlying body. Check spaces and presentation explicitly because `mtef/decode/verify.rs` ignores `mspace`. Check the EMF drawing separately from its embedded data. Repeat after editing a value, with stale metadata, at multiple font sizes and through Office integration.

## Risks / Trade-offs

- [Package versions and name collisions] → Record the provider and exact tested grammar. Keep literal TikZ behavior separate from equation parsing.
- [Loss of source after a Word save] → Reconstruct editable structure first and accept equivalent portable LaTeX on return.
- [A source comment masks a damaged equation] → Verify comment-free decoding, independent rendering and actual application edits.
- [Repeated conversion accumulates wrappers or spacing] → Run a second round trip and compare canonical structure and visual layout.
- [A backend cannot encode a supported form] → Fix the backend before advertising the form. Preserve original content and report errors on failure.

## Migration Plan

Introduce fixtures and shared metadata first. Deliver quantities and school equations, then advanced forms, followed by the remaining desktop and TikZ suggestions. Run conversion checks within each phase. No data migration is required. If a form needs rollback, withdraw its completion and acceptance together, retain decoding of the ordinary structures and verify that older readers can ignore the unsupported source comment.
