# docx-smart-conversion Specification

## Purpose

Provides smart, target-oriented `.docx` equation conversion across the core library, document conversion service, and CLI so mixed documents containing OMML, legacy Equation Editor / WMF equations, and existing MathType OLE objects are normalized to a chosen target format (`To Modern MathType` or `To OMML`) in a single deterministic pass.

## Requirements

### Requirement: Smart target-based conversion to Modern MathType
Converting a `.docx` document with target **To Modern MathType** SHALL detect and convert all supported equation forms (OMML, `mc:AlternateContent` MathType wrappers, MathType/legacy OLE runs, and standalone MTEF metafiles) across `word/document.xml` and related story parts in one document-order pass into modern `Equation.DSMT4` OLE objects with rendered previews, without double-converting fallbacks, while removing unreferenced replaced parts.

#### Scenario: Mixed three-format document converts all equations in a single pass
- **WHEN** a `.docx` document contains an OMML equation (`<m:oMath>`), a legacy Equation Editor or standalone WMF/EMF equation, and an existing modern MathType (`Equation.DSMT4`) equation, and is converted with target **To Modern MathType**
- **THEN** all three equations are normalized into modern `Equation.DSMT4` OLE objects with rendered previews in deterministic document order, `summary.found` and `summary.converted` each equal `3`, and replaced legacy/old OLE and preview files no longer remain unreferenced in the output package

#### Scenario: AlternateContent with OMML fallback is processed once
- **WHEN** a `.docx` document contains an `mc:AlternateContent` element wrapping a MathType OLE object alongside an `<mc:Fallback><m:oMath>` element, and is converted with target **To Modern MathType**
- **THEN** the equation is counted and converted exactly once without separately converting the nested `<m:oMath>` fallback

#### Scenario: Optional modern re-typeset policy controls existing DSMT4 handling
- **WHEN** conversion options leave the modern re-typeset policy at its default (`true`)
- **THEN** existing `Equation.DSMT4` equations are re-typeset alongside OMML and legacy equations
- **AND** when a caller disables modern re-typesetting (`false`), already-modern `Equation.DSMT4` equations are left untouched while OMML and legacy equations are still converted

#### Scenario: Per-equation failure leaves only the failing equation untouched and records diagnostics
- **WHEN** a mixed `.docx` contains one corrupt legacy OLE/metafile equation or invalid OMML equation alongside valid equations and is converted with target **To Modern MathType**
- **THEN** only the failing equation remains in its original form, `summary.errors` increments by `1`, structured per-equation diagnostics (including binary/text payload where available) are returned, and all other valid equations still convert cleanly

### Requirement: Contextual automatic font sizing for smart DOCX conversion
When converting a `.docx` document to **To Modern MathType** or **To OMML** with automatic font sizing enabled (default: `font_pt: None` / `--font-size auto`), the pipeline SHALL resolve each equation's point size from its WordprocessingML context (direct run, adjacent text runs, paragraph properties, style chains, `docDefaults`, fallback `12.0 pt`), apply it to previews or emitted OMML `<w:sz>`/`<w:szCs>`, and override context when a fixed size is supplied.

#### Scenario: Auto mode matches per-paragraph and adjacent text run font sizes for both targets
- **WHEN** a `.docx` document contains a `16 pt` heading paragraph, a `13 pt` body paragraph, and a paragraph whose visible text runs are `12 pt` while its style or `<w:pPr>` is `14 pt`, and is converted to **To Modern MathType** or **To OMML** with `font_pt: None` (Auto)
- **THEN** each converted equation matches its surrounding text size (`16 pt`, `13 pt`, and `12 pt` respectively — rendered at that size for Modern MathType and written via `<w:sz>`/`<w:szCs>` in `<m:r>` and `<m:ctrlPr>` for OMML)

#### Scenario: Explicit fixed font size overrides document context
- **WHEN** a `.docx` document with `14 pt` paragraphs is converted to **To Modern MathType** or **To OMML** with an explicit fixed font size (e.g. `font_pt: Some(11.0)` or `--font-size 11`)
- **THEN** every converted equation uses `11 pt` regardless of the paragraph or document style size

#### Scenario: Document without font size metadata falls back to 12 pt
- **WHEN** a minimal `.docx` without `word/styles.xml` or `<w:sz>` attributes is converted to **To Modern MathType** or **To OMML** with Auto font sizing
- **THEN** converted equations use the `12.0 pt` fallback size

### Requirement: Smart target-based conversion to OMML
Converting a `.docx` document with target **To OMML** SHALL automatically detect and convert all modern MathType OLE (`Equation.DSMT4`), legacy Equation Editor OLE (`Equation.3`, `Equation.2`), `mc:AlternateContent` MathType wrappers, and standalone `.wmf`/`.emf` metafiles containing embedded MTEF into native Word OMML (`<m:oMath>`) in a single pass while leaving existing native OMML equations untouched and removing unreferenced replaced OLE/preview parts.

#### Scenario: Mixed document converts legacy and modern MathType to OMML while preserving existing OMML
- **WHEN** a `.docx` document contains an existing OMML equation, a legacy `Equation.3` or standalone WMF equation, and a modern `Equation.DSMT4` equation, and is converted with target **To OMML**
- **THEN** the legacy and modern MathType equations are converted into native `<m:oMath>` elements, the existing OMML equation remains intact without being counted as an error, and orphaned OLE/preview parts are removed

### Requirement: Unified target-based CLI interface
`eqntide-cli` SHALL expose target-oriented conversion via `--to <mathtype|omml>` (defaulting to `mathtype` when omitted), SHALL retain `-r` / `--to-omml` as a shorthand equivalent to `--to omml`, SHALL accept `--font-size <auto|PT>` (defaulting to `auto`), SHALL reject removed legacy upgrade flags (`-u`, `--upgrade`, `--upgrade-target`), and SHALL derive default output paths using `_mathtype` or `_omml` suffixes.

#### Scenario: Explicit target flags select smart conversion pipelines
- **WHEN** the user runs `eqntide-cli --to mathtype mixed.docx` or `eqntide-cli mixed.docx`
- **THEN** `eqntide-cli` converts OMML, legacy, and existing MathType equations to Modern MathType and writes `mixed_mathtype.docx` by default
- **AND** when the user runs `eqntide-cli --to omml mixed.docx` or `eqntide-cli -r mixed.docx`
- **THEN** `eqntide-cli` converts modern and legacy MathType equations to OMML and writes `mixed_omml.docx` by default

#### Scenario: Removed legacy upgrade CLI flags fail argument parsing
- **WHEN** the user invokes `eqntide-cli --upgrade input.docx` or `eqntide-cli --upgrade-target omml input.docx`
- **THEN** argument parsing fails with a usage error (exit code `2`)

### Requirement: Canonical two-target document conversion service API
The in-process document conversion service SHALL accept only the two canonical targets `"omml"` and `"mathtype"`, routing `"omml"` to smart **To OMML** conversion and `"mathtype"` to smart **To Modern MathType** conversion, and SHALL reject obsolete directional or legacy upgrade target aliases with HTTP-equivalent status `400`.

#### Scenario: Canonical targets succeed and obsolete aliases are rejected
- **WHEN** a caller invokes document conversion with `target = "omml"` or `target = "mathtype"`
- **THEN** the service executes the corresponding smart conversion pipeline and returns both summary counts and equation diagnostics
- **AND** when a caller passes an obsolete target string such as `"upgrade_omml"`, `"upgrade_mathtype"`, `"legacy_to_omml"`, or `"omml_to_mathtype"`
- **THEN** the service returns a `400` error indicating an unknown target

### Requirement: CLI document conversion aligns with engine service validation and release version identity
The `eqntide-cli` document conversion subcommands SHALL route through the shared engine document conversion service so explicit `--font-size` validation accepts the same `1.0..=200.0` pt range and atomic staging behavior as desktop conversion, and `eqntide-cli --version` SHALL report the full release version identity (including prerelease tag suffixes) across Linux, Windows, and macOS.

#### Scenario: CLI accepts full service font-size bounds and rejects out-of-range sizes
- **WHEN** a user runs `eqntide-cli` document conversion with `--font-size 1` or `--font-size 200` versus `--font-size 0.5` or `--font-size 201`
- **THEN** `1` and `200` succeed using the shared document conversion service, while `0.5` and `201` fail with a validation error matching the engine service bounds

#### Scenario: CLI reports full release version on all platforms
- **WHEN** `eqntide-cli --version` is invoked on Linux, Windows, or macOS from a prerelease or tagged build
- **THEN** the reported version matches the shared engine release version string rather than dropping prerelease suffixes on non-macOS builds
