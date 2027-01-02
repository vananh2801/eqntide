# engine-codecs-conversion Specification

## Purpose

Defines bidirectional MTEF, OMML, DOCX parallel/smart conversion, LaTeX source comment fidelity, and privacy-safe error report exports.

## Requirements

### Requirement: Equation Editor 3.0 space typeface decoding
When decoding MTEF `REC_CHAR` records with typeface `24` (`fnSPACE` in Equation Editor 3.0 / MTEF v3), codes `0xEB01`..=`0xEB08` SHALL decode to spacing (`<mspace>` or whitespace `<mtext>`), never to Unicode arrow glyphs (`⥂`, `⥄`, `⤢`, `⤡`).

#### Scenario: Closed interval with thin spaces in Equation.3 decodes without arrows
- **WHEN** an `Equation.3` MTEF v3 binary encodes `[0 ; \pi/2]` using typeface `24` and code `0xEB02` around `;`
- **THEN** the decoded MathML and OMML contain spaces around `;` and do not contain `⥄` (`U+2944`)

### Requirement: Fallback character decoding when OPT_CHAR_NO_MT is set
When an MTEF `REC_CHAR` record has `OPT_CHAR_NO_MT` set and carries an `enc_8` or `enc_16` character code, the decoder SHALL map and preserve that character code using the record's typeface instead of discarding it and returning `None`.

#### Scenario: Character record with OPT_CHAR_NO_MT retains its glyph
- **WHEN** an MTEF v5 stream contains a `REC_CHAR` record with `OPT_CHAR_NO_MT` and `OPT_CHAR_ENC_8` set for an ASCII or Symbol byte
- **THEN** the decoded MathML includes the corresponding character node rather than dropping it

### Requirement: Nudge consumption on REC_EMBELL records
When an MTEF `REC_EMBELL` record has the `OPT_NUDGE` flag set in its options byte, the decoder SHALL consume the nudge payload before reading subsequent records.

#### Scenario: Nudged embellishment does not corrupt following MTEF records
- **WHEN** an MTEF stream contains a character followed by an `OPT_NUDGE`-flagged `REC_EMBELL` and trailing sibling characters
- **THEN** the trailing sibling characters decode intact without stream misalignment

### Requirement: Horizontal brace, under-accent, and directional arrow fidelity
MTEF decoding SHALL emit horizontal curly braces (`U+23DE`/`U+23DF`) for `tmHBRACE`, include `accentunder="true"` on under-accent templates 25–28, and preserve left vs right orientation for harpoons and paired arrows in `tmARROW`.

#### Scenario: Horizontal brace and directional harpoons preserve semantics
- **WHEN** MTEF records encode `tmHBRACE` over/under-braces, under-embellishments 25–28, and one-sided harpoons in `tmARROW`
- **THEN** the decoded MathML emits `U+23DE`/`U+23DF`, sets `accentunder="true"` on the under-accents, and distinguishes left-facing from right-facing harpoons/double-arrows

### Requirement: Stretchy fence template fidelity and mathematical double-bracket normalization
When decoding MTEF fence templates (`tmPAREN`, `tmBRACK`, `tmBRACE`, `tmANGLE`, `tmBAR`, `tmDBAR`, `tmFLOOR`, `tmCEILING`, `tmOBRACK`, `tmINTERVAL`, and `tmDIRAC`), the decoder SHALL emit `stretchy="true"` with `form="prefix"` / `form="postfix"` on outer delimiters and decode `tmOBRACK` as mathematical white square brackets (`U+27E6`/`U+27E7`), while plain bracket `CHAR` records stay `stretchy="false"`.

#### Scenario: Paired, matrix, interval, and single-sided MTEF fences stretch around tall content
- **WHEN** equations with `\| \frac{1}{2} x \|`, `\llbracket \frac{a}{b} \rrbracket`, `pmatrix`, intervals, or single-sided fences round-trip through OLE/MTEF
- **THEN** the decoded MathML emits `stretchy="true"` and `form` attributes on the template delimiters so `[via OLE/MTEF]` renders stretched delimiters and `⟦`/`⟧` identically to `[Orig]` and `[via OMML]`

#### Scenario: CJK white square bracket codepoints render with mathematical glyphs
- **WHEN** decoded or imported MathML `<mo>` nodes contain `U+301A` or `U+301B`
- **THEN** display glyph mapping resolves them to `U+27E6` (`⟦`) and `U+27E7` (`⟧`) so bundled `STIXTwoMath` renders without missing-glyph boxes (`[?]`)

### Requirement: Bold digits and custom big-operator limits preserve semantics across MTEF roundtrips
When decoding MTEF streams, numeric digits encoded with `TF_VECTOR` SHALL retain `mathvariant="bold"`, and `tmSUMOP`/`tmINTOP` large operators wrapped in single-child `<mstyle>` elements SHALL serialize to LaTeX without wrapping the operator base in `{\displaystyle ...}`.

#### Scenario: Bold digits survive MTEF and OMML roundtrips
- **WHEN** `\mathbf{x^{2}+2}` is encoded to MTEF and decoded back to MathML, OMML, and LaTeX
- **THEN** every decoded numeric `<mn>` token retains `mathvariant="bold"`

#### Scenario: Custom MTEF big operators preserve limit placement across LaTeX re-parse
- **WHEN** `\bigwedge\limits_{a}^{b} P`, `\bigwedge\nolimits_{a}^{b} P`, and `\bigoplus\limits_{i=1}^{n} A_{i}` roundtrip through MTEF, `mathml_to_latex`, and `parse_latex_to_mathml`
- **THEN** the exported LaTeX omits `{\displaystyle ...}` wrappers around the operator and re-parses stacked `<munderover>` vs side `<msubsup>` limits faithfully

### Requirement: Current source on every MTEF save
EqnTide SHALL embed a TeX Input Language comment for each MTEF equation with verifiable, losslessly representable LaTeX. It SHALL prefer valid committed source and otherwise generate equivalent source from the current equation. OLE and every accompanying MTEF-bearing preview SHALL contain identical MTEF.

#### Scenario: Insert Equation from canvas
- **WHEN** a user inserts a fraction using the palette and types the operands directly
- **THEN** the saved equation includes generated LaTeX for the completed fraction even without Toggle LaTeX

#### Scenario: Edit Equation from canvas
- **WHEN** a user changes 1 to 3 in an existing equation and saves via Edit Equation
- **THEN** reopening shows the updated expression in both the canvas and embedded LaTeX, including when the original had no comment

#### Scenario: Batch conversion
- **WHEN** desktop or CLI batch conversion produces MTEF from representable OMML
- **THEN** each converted object and its MTEF-bearing preview contain the same generated source and body

#### Scenario: No reliable serialization
- **WHEN** a draft is invalid and no equivalent source can be safely serialized for the committed equation
- **THEN** the saved body retains the committed equation without a misleading source comment

### Requirement: Explicit formatting boundaries
EqnTide SHALL restore verified source groups on reopen and preserve unaffected explicit groups during partial edits. Equivalent spacing and script brace normalization are permitted.

#### Scenario: Typed or toggled LaTeX
- **WHEN** Insert Equation or Toggle LaTeX saves \mathit{ABC}, \mathrm{kg/m}, \mathbf{(c.g.c)} or \mathbf{x^2-2x+1=0} and Edit Equation reopens it
- **THEN** each original command still encloses its complete argument

#### Scenario: Distinct scopes remain distinct
- **WHEN** the user edits a trailing number outside \mathbf{a}\mathbf{b}, \mathbf{a+b} or \mathbf{a}+\mathbf{b} and saves
- **THEN** each expression retains its original grouping and operator scope after reopening

### Requirement: Safe source recovery
Readers SHALL accept only bounded, parseable source consistent with the current body. Missing, stale, malformed or unsupported comments SHALL leave any independently readable body usable.

#### Scenario: External edit
- **WHEN** a MathType edit removes the comment or updates the equation body to 3 while an older source comment still says 1
- **THEN** the stale source comment is rejected and the decoded equation body containing 3 is used

#### Scenario: Paired OLE and preview disagreement
- **WHEN** an equation's preview metafile and paired OLE contain different valid MTEF payloads (for example, a broken OLE link) or an unreadable preview paired with a valid OLE
- **THEN** a readable preview (after existing legacy headerless preview repair) takes precedence over a mismatched OLE, and a valid OLE is used when the preview is missing or unreadable
- **AND** any source comment is accepted only when it verifies against the chosen body

#### Scenario: Legacy or malformed input
- **WHEN** an equation has no comment or a safely skippable invalid comment
- **THEN** the body opens using ordinary MTEF decoding without executing embedded commands

### Requirement: Logical lines in editable equation bodies
Desktop SHALL show internal CRLF, CR, LF and vertical tab breaks in verified LaTeX bodies as single newlines.

#### Scenario: Edit a toggled equation
- **WHEN** the embedded source contains multiple paragraphs and a LaTeX row separator
- **THEN** the editor preserves the paragraphs and the literal row separator

#### Scenario: Display delimiters on separate lines
- **WHEN** Toggle LaTeX converts a display expression with separate delimiter lines to a verified MathType picture and back
- **THEN** the line breaks immediately inside the delimiters survive

### Requirement: Default explicit math font on generated OMML runs and control properties
When converting MathType or MathML equations into Word OMML (`<m:oMath>`) through document batch conversion, CLI `--to-omml`, legacy OMML upgrade, or FlatOPC snippet output without an explicit font override, every `<m:r>` run and every structural OMML property element (`*Pr` containing `<m:ctrlPr>`) SHALL receive an explicit math font (`Cambria Math`, or the document's configured `<m:mathFont>` when specified).

#### Scenario: Batch or CLI conversion emits explicit Cambria Math run properties by default
- **WHEN** a MathType `.docx` document is converted to OMML via Batch DOCX, `upgrade_omml`, or CLI `--to-omml` without `--math-font`
- **THEN** every generated `<m:r>` element contains `<w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math" w:cs="Cambria Math"/></w:rPr>` and structural `*Pr` elements include matching `<m:ctrlPr>` run properties

#### Scenario: Explicit math-font option overrides the default font
- **WHEN** the caller supplies an explicit math font such as `STIX Two Math`
- **THEN** all generated `<m:r>` runs and `<m:ctrlPr>` properties use `STIX Two Math` instead of `Cambria Math`

### Requirement: Set-minus backslash operator normalization in OMML
When MathML contains an operator or standalone MathType backslash symbol representing set difference (literal `\` in `<mo>`), OMML encoding SHALL emit Unicode Set Minus (`∖`, `U+2216`) rather than raw ASCII backslash (`\`).

#### Scenario: Set difference equation renders cleanly without StarMath escape corruption
- **WHEN** a MathType equation representing $D = \mathbb{R} \setminus \{-1\}$ uses ASCII `\` as the set difference operator and is converted to OMML
- **THEN** the emitted OMML text run contains `∖` (`U+2216`) instead of literal `\`

### Requirement: Empty script base normalization
When normalizing MathML script constructs (`msub`, `msup`, `msubsup`, `munder`, `mover`, `munderover`) before OMML encoding, if a script node has an empty base (`children[0]`) and non-empty scripts, normalization SHALL replace the empty base with a neutral non-breaking base (`\u{00A0}`) or merge/unwrap cleanly so no empty `<m:e/>` dotted placeholder slot is emitted.

#### Scenario: Empty script base does not produce an empty OMML base element
- **WHEN** a MathML `<msub>` has an empty base `<mrow/>` and subscript `CT` and is converted to OMML
- **THEN** the resulting `<m:sSub><m:e>` element is non-empty rather than an unpopulated `<m:e/>`

### Requirement: Required arguments for empty limit objects
When converting childless MathML `mover` or `munder` nodes to OMML, the encoder SHALL emit the corresponding limit object with both a base argument and a limit argument, in schema order, even when both arguments are empty.

#### Scenario: Childless upper limit contains both required arguments
- **WHEN** `<math><mover/></math>` is converted to OMML
- **THEN** its `m:limUpp` object contains `m:e` followed by `m:lim`, both empty, rather than a childless `m:limUpp`

#### Scenario: Childless lower limit contains both required arguments
- **WHEN** `<math><munder/></math>` is converted to OMML
- **THEN** its `m:limLow` object contains `m:e` followed by `m:lim`, both empty, rather than a childless `m:limLow`

#### Scenario: Empty limit nested in another structure remains valid
- **WHEN** a childless `mover` or `munder` is nested in a fraction or matrix cell and converted to OMML
- **THEN** the nested limit object retains both required arguments without altering its surrounding structure

### Requirement: Supported matrix dimensions
OMML matrix encoding SHALL accept at most 256 rows and 64 columns, measuring columns by the widest row after filtering matrix rows and cells. It SHALL reject oversized matrices with a descriptive conversion error and SHALL NOT silently truncate or return partially encoded OMML.

#### Scenario: Maximum supported dimensions remain encodable
- **WHEN** matrices with 256 rows and one column, or one row and 64 columns, are converted to OMML
- **THEN** conversion succeeds and retains every input cell

#### Scenario: Too many columns are rejected
- **WHEN** a matrix contains a row with 65 cells, including when other rows are shorter
- **THEN** conversion fails with an error identifying the column limit instead of returning an invalid `m:mr`

#### Scenario: Too many rows are rejected
- **WHEN** a matrix contains 257 rows
- **THEN** conversion fails with an error identifying the row limit instead of returning an invalid `m:m`

#### Scenario: Nested oversized matrix is rejected
- **WHEN** an oversized matrix is nested in an otherwise supported expression
- **THEN** conversion of that expression fails rather than returning invalid nested OMML

### Requirement: Valid minimum matrix dimensions
OMML matrix encoding SHALL preserve the normalization of empty and ragged MathML matrices to at least one row and one cell per row, padding shorter rows to the widest supported row without dropping content.

#### Scenario: Empty matrix retains a required row and cell
- **WHEN** an empty `mtable`, or an `mtable` containing empty `mtr` nodes, is converted to OMML
- **THEN** the result contains at least one `m:mr` and every row contains at least one `m:e`

#### Scenario: Ragged supported matrix retains and pads cells
- **WHEN** a matrix has supported dimensions and rows of different lengths
- **THEN** all row contents are preserved and shorter rows are padded with empty `m:e` arguments to the widest row

### Requirement: Deterministic parallel equation conversion within a document
The `.docx` conversion pipelines (**To Modern MathType** and **To OMML**) SHALL parallelize independent per-equation computation across available CPU cores while assembling the output package in deterministic document order.

#### Scenario: Multi-equation document produces deterministic output across parallel workers
- **WHEN** a `.docx` document containing multiple equations across `word/document.xml` and related parts is converted with parallel execution enabled
- **THEN** all convertible equations are processed, package part names (`oleObject*.bin`, `equation*.emf`/`equation*.png`) and relationship IDs (`rId*`) are assigned in deterministic document order, and the resulting document matches single-threaded semantics

#### Scenario: Per-equation error isolation is preserved under parallel execution
- **WHEN** one equation inside a `.docx` fails to decode, encode, or render while other equations succeed
- **THEN** only the failing equation is left untouched and counted in `errors`, while all other valid equations are converted and written to the output `.docx`

### Requirement: Bounded-memory CLI directory batch conversion with multi-core per-document parallelism
CLI directory conversion SHALL process discovered `.docx` files one file at a time (preventing unbounded peak RAM across large files) while parallelizing equation computation and ZIP compression inside each file up to the configured or default concurrency limit and reporting ordered summary and progress output.

#### Scenario: Directory batch converts files sequentially with multi-core per-file parallelism
- **WHEN** `eqntide-cli` converts a directory containing multiple `.docx` files
- **THEN** files are processed one at a time in deterministic order (using multi-core parallelism inside each file), preserving relative directory structure and reporting accurate aggregate `found`, `converted`, `skipped`, and `errors` counts

#### Scenario: User overrides worker concurrency via CLI
- **WHEN** the user specifies a concurrency limit (e.g., `--jobs N`) for `eqntide-cli`
- **THEN** conversion respects the requested worker bound within each file without exceeding it or failing on single-thread (`--jobs 1`) mode

### Requirement: Cooperative cancellation during document conversion
Document conversion entry points used by interactive batch workflows SHALL support cooperative cancellation checks so long-running conversions can abort cleanly before committing output.

#### Scenario: Cancelled conversion leaves no committed output
- **WHEN** cancellation is signaled before a `.docx` conversion finishes assembling and writing its output
- **THEN** the conversion aborts cleanly without committing partial output to the destination path

### Requirement: Bounded-memory chunked parallel equation processing within a document
The `.docx` conversion pipelines (**To Modern MathType** and **To OMML**) SHALL process equations inside each XML part in bounded parallel chunks rather than materializing all prepared equation binaries, previews, and rewritten XML subtrees simultaneously, while producing deterministic output identical to unchunked execution.

#### Scenario: Large multi-thousand-equation document executes in bounded chunks
- **WHEN** a `.docx` document containing thousands of equations is converted using multi-core parallelism
- **THEN** equation preparation runs in bounded chunks with completed equation payloads assembled and intermediate per-chunk buffers released before advancing to the next chunk, preserving deterministic part names, relationship IDs, and summary counts

### Requirement: File-backed streaming ZIP packaging with atomic commit and untouched-entry pass-through
File-based `.docx` conversion entry points SHALL stream input archives directly from disk without buffering the entire input and output `.docx` files simultaneously in memory, SHALL pass through unmodified archive entries without decompressing and recompressing them, SHALL enforce existing per-entry and total decompressed size limits, and SHALL write output through a temporary file committed atomically so in-place conversions and cancelled runs never corrupt source files.

#### Scenario: In-place file conversion preserves source integrity on cancellation or failure
- **WHEN** a file-based `.docx` conversion targets the same path as the input file and is cancelled or encounters an I/O or archive error before completion
- **THEN** the incomplete temporary file is discarded and the original `.docx` file remains unmodified

#### Scenario: Unmodified media and non-equation parts pass through without full recompression
- **WHEN** a `.docx` document containing unmodified images, styles, or non-equation parts is converted via file-based entry points
- **THEN** unmodified archive entries are copied into the output package without holding full decompressed copies alongside all converted parts, while newly generated or modified parts are compressed and written deterministically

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
The `eqntide-cli` document conversion subcommands SHALL route through the shared engine document conversion service so explicit `--font-size` validation accepts the same `1.0..=200.0` pt range and atomic staging behavior as desktop conversion, and `eqntide-cli --version` SHALL report the full release version identity (including prerelease tag suffixes) across Linux and Windows.

#### Scenario: CLI accepts full service font-size bounds and rejects out-of-range sizes
- **WHEN** a user runs `eqntide-cli` document conversion with `--font-size 1` or `--font-size 200` versus `--font-size 0.5` or `--font-size 201`
- **THEN** `1` and `200` succeed using the shared document conversion service, while `0.5` and `201` fail with a validation error matching the engine service bounds

#### Scenario: CLI reports full release version on all platforms
- **WHEN** `eqntide-cli --version` is invoked on Linux or Windows from a prerelease or tagged build
- **THEN** the reported version matches the shared engine release version string without dropping prerelease suffixes

### Requirement: Per-action error report bundles group all conversion failures into named folders
When one or more errors occur during Toggle TeX, Insert, Edit, or DOCX conversion (**To OMML** or **To Modern MathType**) via `eqntide-desktop`, the local bridge, or `eqntide-cli`, the system SHALL create one bundle folder named `eqntide-error_<YYYYMMDD_HHMMSS>_<operation>/` containing a Markdown report `<folder-name>.md`, grouping all failures from the same user action, editor session, or CLI/batch run into that single bundle regardless of equation source format.

#### Scenario: Multiple Toggle TeX failures from one click append to one bundle
- **WHEN** a user invokes Toggle TeX once and two formulas fail within that action (`action_id`)
- **THEN** the exporter creates a single `eqntide-error_<YYYYMMDD_HHMMSS>_toggle-tex/` directory containing `<folder-name>.md` with both errors recorded sequentially

#### Scenario: Insert and Edit session failures group by session ID
- **WHEN** an Office session fails during open, render, update, or client-side insertion
- **THEN** all errors for that session are written to one `eqntide-error_<YYYYMMDD_HHMMSS>_insert/` or `eqntide-error_<YYYYMMDD_HHMMSS>_edit/` bundle

#### Scenario: CLI and Desktop Batch DOCX conversions group all equation failures per run
- **WHEN** a CLI or Desktop Batch run targeting **To OMML** or **To Modern MathType** encounters equation or document errors (from OMML, legacy OLE/metafile, or existing MathType sources)
- **THEN** all errors from that run are recorded in one `eqntide-error_<YYYYMMDD_HHMMSS>_convert-omml/` or `eqntide-error_<YYYYMMDD_HHMMSS>_convert-mathtype/` bundle

#### Scenario: Successful runs create no error report bundle
- **WHEN** Toggle TeX, Insert, Edit, or DOCX conversion completes with zero errors
- **THEN** the exporter creates no report folder on disk

### Requirement: Binary and file payloads are saved under payloads with collision-free names
When a failing equation carries a binary or file-backed payload (such as OLE `.bin`, EMF `.emf`, or WMF `.wmf`), the exporter SHALL write the payload into a `payloads/` subdirectory inside the bundle folder, deduplicate colliding filenames with numeric suffixes (such as `ole.bin`, `ole_2.bin`), and reference each saved file via a relative path in the Markdown report.

#### Scenario: Duplicate OLE payload filenames within one bundle are deduplicated
- **WHEN** two failing equations in the same action or batch run both supply an `ole.bin` (or `oleObject1.bin`) binary payload
- **THEN** the exporter writes `payloads/ole.bin` and `payloads/ole_2.bin` (or `payloads/oleObject1.bin` and `payloads/oleObject1_2.bin`) inside the bundle folder
- **AND** the Markdown report links each numbered error entry to its exact saved payload path

#### Scenario: Text-only failures omit empty payloads subdirectory
- **WHEN** all errors in a bundle have only short text payloads (such as LaTeX or MathML) written inline in the Markdown report
- **THEN** the bundle contains `<folder-name>.md` without creating an empty `payloads/` directory

### Requirement: Error report directory is shared across Desktop, Bridge, and CLI with override support
Desktop, Bridge and CLI SHALL use `error_report_dir` from `settings.<version>.json`. If that file is absent, they SHALL read the highest-SemVer `settings.<ver>.json` or legacy `settings.json` without modifying it. Unset or invalid values SHALL default to `<data_local_dir>/error-reports`. The CLI `--error-report-dir <DIR>` flag SHALL override this resolution for that invocation without changing preferences.

#### Scenario: CLI and bridge honor the folder configured in Desktop settings
- **WHEN** the user configures a custom `error_report_dir` in Desktop settings and runs `eqntide-cli` or `eqntide-cli --server`
- **THEN** error bundles are written inside that configured directory

#### Scenario: CLI and bridge fall back to newest prior versioned settings before first Desktop launch
- **WHEN** version `<V>` is installed over an older version whose `settings.<older>.json` (or legacy `settings.json`) configures a valid `error_report_dir`, and `eqntide-cli` or `eqntide-cli --server` runs before Desktop creates `settings.<V>.json`
- **THEN** the exporter reads `error_report_dir` from the highest SemVer existing settings file without modifying or renaming files in the configuration directory

#### Scenario: CLI flag overrides persisted export directory
- **WHEN** the user invokes `eqntide-cli --error-report-dir /custom/dir input.docx` and an error occurs
- **THEN** the bundle is written under `/custom/dir` without modifying any persisted settings file

### Requirement: Retention policy caps EqnTide bundles at 50 without touching unrelated files
After creating a new bundle in the export directory, the exporter SHALL retain at most 50 `eqntide-error_*` directories by removing the oldest EqnTide-owned bundles first, and SHALL NEVER modify or delete unrelated files or folders in that directory.

#### Scenario: Creating the 51st bundle prunes only the oldest EqnTide bundle
- **WHEN** the export directory already contains 50 `eqntide-error_*` folders plus unrelated user files and a new error bundle is created
- **THEN** the oldest `eqntide-error_*` folder is removed so 50 EqnTide bundles remain
- **AND** all unrelated user files and folders remain untouched

### Requirement: Error reports redact personal information and write atomically
Error report Markdown files and payloads SHALL exclude personal filesystem paths containing user directories (recording only document basenames), usernames, hostnames, bridge authentication tokens, and desktop single-instance IPC secrets, and report writes SHALL use atomic sibling temporary files inside the bundle directory so concurrent or interrupted writes never corrupt reports.

#### Scenario: Document paths and secrets are redacted from exported Markdown
- **WHEN** an error occurs while converting `/home/alice/private/exam.docx` or handling an authenticated bridge request
- **THEN** the exported `.md` file records only `exam.docx` (never `/home/alice/...`) and contains no `X-EqnTide-Token` value or OS username

#### Scenario: Desktop IPC secret is redacted from exported Markdown
- **WHEN** `eqntide-desktop` records an editor or URI diagnostic error while holding an active `ipc.secret` value
- **THEN** the exported `.md` file and inline text payloads MUST scrub any occurrence of the `ipc.secret` token to `<REDACTED>`

### Requirement: CLI and Desktop surface saved report locations when errors occur
When an error report bundle is written, `eqntide-cli` SHALL print the saved bundle path to stderr and `eqntide-desktop` SHALL surface a concise status notification indicating that an error report was saved.

#### Scenario: CLI prints saved bundle location on conversion failure
- **WHEN** `eqntide-cli` fails to convert one or more equations and writes a report bundle
- **THEN** stderr includes a line stating the saved error report bundle path
