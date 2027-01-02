# engine-render-layout Specification

## Purpose

Defines mathematical box layout, font backend behavior, and MathML rendering and arrow parity.

## Requirements

### Requirement: Unified math axis height from font constants
All layout modules (`bigop`, `delimiter`, `enclosure`, `fence`, `integral`, `matrix`, `row`, `script`) SHALL obtain the mathematical axis height from `self.font_set.constants().axis_height` rather than a hardcoded constant.

#### Scenario: Axis-aligned elements share the font table axis height
- **WHEN** big operators, stretchy delimiters, evaluation bars, matrices, or horizontal strikes are laid out
- **THEN** vertical centering around the mathematical axis uses `constants.axis_height * em` and produces identical coordinates for `STIXTwoMath-Regular.ttf`

### Requirement: Style-aware inter-atom horizontal spacing
`Layout::row` and `Layout::spacing` SHALL apply *The TeXbook* (Ch. 18 / Appendix G Rule 20) inter-atom spacing conditional on `MathContext`: full `THIN` (`3/18 em`), `MED` (`4/18 em`), and `THICK` (`5/18 em`) spacing in `Display` and `Text` styles, while suppressing `MED` (`Bin`) and `THICK` (`Rel`) spacing (and non-operator `THIN` spacing) in `Script` and `ScriptScript` styles.

#### Scenario: Display and Text rows preserve standard TeX operator spacing
- **WHEN** binary operators, relations, large operators, and punctuation are laid out in `MathContext::DISPLAY` or `MathContext::TEXT`
- **THEN** adjacent atom classes receive the existing `3/18 em`, `4/18 em`, and `5/18 em` spacing

#### Scenario: Script and ScriptScript rows compact binary and relational spacing
- **WHEN** expressions such as `x^{a+b}`, `x_{i=1}`, or `A_{i,j}` are laid out inside `Script` or `ScriptScript` contexts
- **THEN** binary (`Bin`) and relational (`Rel`) operators and punctuation (`Punct`) omit `MED`/`THICK`/`THIN` inter-atom padding while retaining `THIN` spacing adjacent to `Op` atoms where TeX specifies it

### Requirement: Selective preservation of MathType/OMML parity and font-fitted geometry
Layout standardization SHALL preserve MathType/OMML full-size fraction numerators/denominators in `Display`/`Text` styles, continuous delimiter assembly, and existing stretchy arrow and contour integral assembly, and every layout adjustment MUST be visually verified against `STIXTwoText` + `STIXTwoMath` rendered sheets.

#### Scenario: Visual inspection sheets remain clean and round-trip consistent
- **WHEN** `cargo test --test export_verification -- --nocapture` renders `target/test_exports/visual/`
- **THEN** `14_roundtrip_p1.png`, `14_roundtrip_p2.png`, and `15_layout_edge_cases.png` show balanced fences, legible non-colliding sub/superscripts, and consistent `[Orig]`, `[via OMML]`, and `[via OLE/MTEF]` structure

### Requirement: Explicit stretchy fence distinction from plain delimiters
The layout engine SHALL stretch vertical delimiters only when marked as explicit stretchy fences (`stretchy="true"` or `form="prefix" | "postfix"`) or when a lone `{` or `}` sits adjacent to an `<mtable>`. Plain delimiters without those attributes and delimiters with `stretchy="false"` MUST remain at their natural glyph height.

#### Scenario: Plain parentheses around tall operators or fractions stay at natural glyph height
- **WHEN** an equation contains plain `<mo>(</mo>` and `<mo>)</mo>` without `stretchy="true"` or `form="prefix" | "postfix"` (whether paired around `\frac{1}{2}` or left unmatched after `\sum` in the same row)
- **THEN** both `(` and `)` are laid out at their natural unstretched glyph height rather than stretching to the height of `\sum` or `\frac{1}{2}`

#### Scenario: Explicit `stretchy="false"` delimiters never stretch
- **WHEN** an `<mo>` delimiter carries `stretchy="false"` (such as non-fence parentheses imported from MTEF)
- **THEN** the layout engine keeps it at its natural glyph size regardless of neighboring tall atoms

#### Scenario: Explicit `\left` and `\right` fences and table-adjacent braces preserve vertical stretching
- **WHEN** an equation uses `\left(...\right)`, single-sided `\left. ... \right)`, OMML `<m:d>` (`stretchy="true"`), or a lone `{` / `}` adjacent to an `<mtable>`
- **THEN** those delimiters stretch vertically around their enclosed span or table as before

#### Scenario: Asymmetric accents and superscripts inside `\left...\right` stretch only the exceeding side
- **WHEN** an explicit fence wraps tall one-sided content whose ascent or descent exceeds the delimiter's natural glyph reach while the opposite side stays within natural bounds (such as `\left|\overrightarrow{AB}\right|`, `\left|\vec{a}\right|`, or `\left(x^2\right)`)
- **THEN** the delimiter stretches to cover the exceeding ascent or descent while keeping the opposite side anchored to its natural glyph bound without creating empty overhang below the baseline

### Requirement: Complete interactive hit-region emission for unwrapped rows and whitespace tokens
The layout engine SHALL emit an exact `HitRegion` with the row's own baseline for a top-level `<mrow>` unwrapped under `<math>` as well as for evaluation-bar base rows, and SHALL emit non-zero line height (`asc`/`desc`) and `char_count + 1` caret x positions for whitespace-only `<mtext>` tokens.

#### Scenario: Top-level `<math><mrow>` wrapper carries an exact hit region at the main baseline
- **WHEN** the renderer lays out `<math><mrow><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow></math>` (as produced by OMML or MTEF decoding)
- **THEN** the interactive preview contains an exact `HitRegion` at path `[0]` whose baseline matches the main equation baseline (aligned with the fraction bar) rather than the numerator baseline

#### Scenario: Evaluation-bar base row retains accurate bounds without swallowing limit widths
- **WHEN** the renderer lays out a trailing evaluation bar expression such as `x|_{0}^{1}`
- **THEN** the base expression and each limit slot carry distinct `HitRegion` bounds and baselines without the bar operator region swallowing the limit widths

#### Scenario: Whitespace-only `<mtext>` preserves line height and caret boundaries
- **WHEN** the renderer lays out an `<mtext>` containing only ASCII or Unicode spaces (such as `\u{2009}` or `"  "`)
- **THEN** its `HitRegion` has non-zero height spanning the active baseline line-height and `carets.len() == char_count + 1` spanning from `x` to `x + width`

### Requirement: Baseline-aligned square box layout for interactive placeholder slots
Leaves marked `data-eqntide-placeholder="true"` SHALL have cap-height boxes on the baseline: cap is 0.66 for Display/Text (`ssty=0`), 0.71 for Script (`ssty=1`), and 0.74 for ScriptScript (`ssty=2`). Height SHALL be `cap * em`, descent 0, each horizontal bearing `0.04 * em`, and advance `(cap + 0.08) * em`, with no drawn ink. Unmarked `<mi>□</mi>` and `<mo>□</mo>` tokens SHALL retain natural glyph metrics.

#### Scenario: Empty placeholder slots lay out at cap height on the baseline
- **WHEN** the layout engine lays out an empty placeholder node carrying `data-eqntide-placeholder="true"` in `Display`/`Text`, `Script`, or `ScriptScript` context
- **THEN** its laid-out box and interactive `HitRegion` measure `height = cap * em` (`0.66 * em`, `0.71 * em`, or `0.74 * em` respectively), `width = (cap + 0.08) * em` (`cap * em` square plus `0.04 * em` bearings), `baseline = bottom`, and emit no `U+25A1` glyph contours

#### Scenario: Accents, fractions, radicals, and scripts size tightly around the cap-height placeholder
- **WHEN** `\widehat{□}`, `\overline{□}`, `\boxed{□}`, `\sqrt{□}`, `\frac{□}{□}`, `□|_{□}^{□}`, or `x^{□}` encloses a `data-eqntide-placeholder="true"` node
- **THEN** over-accents, fraction bars, radicals, evaluation bars, and script shifts size directly around the `0.74 * em × 0.66 * em` baseline-aligned placeholder without negative-baseline descent or `U+25A1` overhang

#### Scenario: Literal square characters keep their natural font glyph bounds
- **WHEN** an equation contains `<mi>□</mi>` or `<mo>□</mo>` without `data-eqntide-placeholder="true"`
- **THEN** the layout engine lays out the `U+25A1` glyph from the symbol font with its natural font advance, ascent, and descent

### Requirement: Zero-spacing ordinary classification for explicit `<mo>` atoms
When an `<mo>` element specifies zero horizontal spacing on both sides (both `lspace` and `rspace` parse to `0`, such as `lspace="0em" rspace="0em"` or `lspace="0" rspace="0"`), `Layout::row`, `Layout::atoms_mo`, and `Layout::class_of_node` SHALL classify that atom as `Class::Ord` rather than its default symbol class (`Punct`, `Bin`, `Rel`, `Open`, or `Close`), and SHALL disable vertical delimiter stretching for that atom.

#### Scenario: Ordinary decimal comma and semicolon omit trailing thin space
- **WHEN** `3{,}14` (`<mn>3</mn><mo lspace="0em" rspace="0em">,</mo><mn>14</mn>`) and `a{;}b` are laid out in `MathContext::DISPLAY` or `MathContext::TEXT`
- **THEN** zero horizontal gap is inserted before or after the `,` / `;` glyph, whereas plain `3,14` (`<mo>,</mo>`) retains the standard `3/18 em` trailing `Punct` spacing

#### Scenario: Ordinary colon, binary operators, and relations omit surrounding spacing
- **WHEN** `2{:}3`, `a{+}b`, `a{-}b`, and `a{=}b` are laid out in `MathContext::DISPLAY` or `MathContext::TEXT`
- **THEN** zero horizontal gap is inserted on either side of `:`, `+`, `−`, or `=`, and the total row width equals the sum of glyph advances

#### Scenario: Ordinary bracket delimiters suppress both fence stretching and `Bin` downgrade distortion
- **WHEN** `{]}-1; 1{[}` is laid out in `MathContext::DISPLAY`
- **THEN** `{]}` and `{[}` render at natural unstretched glyph height as `Class::Ord` atoms without distorting spacing rules of ordinary symbols

### Requirement: Single-character `<mtext>` tokens retain text-font ordinary layout
Every non-whitespace `<mtext>` token—including single-character punctuation or operator text such as `<mtext>,</mtext>`, `<mtext>:</mtext>`, `<mtext>;</mtext>`, or `<mtext>+</mtext>`—SHALL be laid out in `Layout::row` as a `Class::Ord` text atom with `Face::Text` (or `Face::Number`/`Face::VectorMatrix` as styled) and full `char_count + 1` caret stops, rather than delegating to math operator spacing.

#### Scenario: Single-character text punctuation renders without automatic math spacing
- **WHEN** `1\text{,}21`, `2\text{:}3`, `a\text{;}b`, or `a\text{+}b` is laid out for canvas, PNG, or EMF preview
- **THEN** zero automatic `Punct`, `Rel`, or `Bin` padding is inserted around the `<mtext>` glyph, and the `<mtext>` hit region emits two caret stops

### Requirement: Actively maintained bundled font parsing backend
The core rendering module SHALL load the bundled STIX Two Text and STIX Two Math fonts, extract OpenType `MATH` and `GSUB` `ssty` tables, resolve glyph indices and metrics, and extract glyph outlines using actively maintained font-parsing crates (`skrifa` / `read-fonts`) without depending on `ttf-parser` or `ab_glyph` (`owned_ttf_parser`).

#### Scenario: Bundled font metrics and OpenType MATH tables remain invariant after backend migration
- **WHEN** the bundled STIX font set is initialized via `fonts()`
- **THEN** OpenType `MATH` constants (`axis_height`, `fraction_rule_thickness`, `script_percent_scale_down`, radical constants), `radical_info` variants and assembly, `italic_correction`, `top_accent_attachment`, `math_kern`, and the 529 `ssty` optical-size alternate mappings MUST match the expected STIX Two Math values

### Requirement: Glyph outline, bounding box, and raster/vector rendering parity
The font backend SHALL extract glyph bounding boxes (`math_glyph_bbox`), pixel-space drawing segments (`Seg`), flattened contour polygons (`glyph_polys`, `math_glyph_polys`), glyph bounds (`ink`, `ink_x`), and pixel coverage (`draw_styled`) in screen coordinates (origin at baseline, y-axis pointing downward) with parity across SVG, PNG, and EMF outputs.

#### Scenario: Optical-size glyph outlines, bounding boxes, and SVG/PNG/EMF renders stay valid
- **WHEN** standard and `ssty`-substituted math glyphs (including line, quadratic, and cubic outline curves) are rendered or queried for ink bounds and polygons
- **THEN** `glyph_segments_styled`, `glyph_polys`, `math_glyph_polys`, `math_glyph_bbox`, `ink`, `ink_x`, and `draw_styled` MUST return non-empty, correctly oriented coordinates and valid SVG, PNG, and EMF outputs without panicking

### Requirement: Extended OpenType MATH layout constants
`MathConstants` extracted from `STIXTwoMath-Regular.ttf` SHALL also expose OpenType `MATH` constants for script drops/bounds, large operator limit gaps and minimum heights, accent base height, overbar/underbar metrics, and skewed fraction gaps with matching `Default` fallbacks and without altering existing `MathConstants` values.

#### Scenario: Extended MATH constants match STIXTwoMath-Regular.ttf
- **WHEN** `fonts()` initializes `MathConstants` from the bundled `STIXTwoMath-Regular.ttf`
- **THEN** existing fields keep their exact prior values and newly added fields (`subscript_top_max`, `subscript_baseline_drop_min`, `superscript_bottom_min`, `superscript_baseline_drop_max`, `superscript_bottom_max_with_subscript`, `space_after_script`, `display_operator_min_height`, `upper_limit_gap_min`, `upper_limit_baseline_rise_min`, `lower_limit_gap_min`, `lower_limit_baseline_drop_min`, `accent_base_height`, `overbar_vertical_gap`, `overbar_rule_thickness`, `overbar_extra_ascender`, `underbar_vertical_gap`, `underbar_rule_thickness`, `underbar_extra_descender`, `skewed_fraction_horizontal_gap`, `skewed_fraction_vertical_gap`) match the `MATH` table normalized by `units_per_em`

### Requirement: Horizontal stretching for wide tilde accents
When laying out and drawing an over-accent or under-accent tilde (`\widetilde` / `U+0303` / `U+02DC` / `~`) with `accent="true"` or stretchy attribute over a multi-character base, the layout renderer SHALL draw a smooth tilde spanning the width of the base expression rather than a fixed short glyph width.

#### Scenario: Stretchy tilde over multi-character base spans full base width
- **WHEN** `\widetilde{xyz}` is laid out and rendered to SVG/PNG/EMF
- **THEN** the drawn tilde path spans across `xyz` comparably to `\widehat{xyz}` rather than covering less than one character

### Requirement: Stacked labeled arrow encoding in OMML
When encoding MathML `<munderover>` whose base is an arrow or harpoon operator (`<mo>`) with top and bottom labels into OMML, the encoder SHALL emit stretched/labeled OMML constructs aligned with `<mover>`/`<munder>` arrow handling rather than compressing the arrow into an unstretched base box.

#### Scenario: Equilibrium arrow with top and bottom labels preserves arrow length in OMML roundtrip
- **WHEN** `A \overset{f}{\underset{g}{\leftrightharpoons}} B` is converted to OMML and re-rendered or roundtripped
- **THEN** the middle arrow scales cleanly to encompass both labels `f` and `g` comparably to the MathML/MTEF representation

### Requirement: Unscaled piece assembly for stretchy labeled arrows
When laying out and rendering a stretchy labeled arrow (`→`, `←`, `↔`, `⇒`, `⇐`, `⇔`, `⇀`, `↼`, `⇁`, `↽`, `⇌`, `⇋`, `↦`, `↤`, `⇄`, `⇆`, and long variants) with overscript and/or underscript labels, the renderer SHALL assemble unscaled arrowheads or caps with tiled shaft extenders rather than scaling the arrow glyph horizontally.

#### Scenario: Opposing and equilibrium labeled arrows preserve arrowhead proportions across wide labels
- **WHEN** `\underset{dfdsfsd}{\rightleftarrows}`, `A \overset{f}{\underset{g}{\rightleftharpoons}} B`, or multi-term long-argument arrow equations are laid out and rendered to SVG, PNG, and EMF
- **THEN** the rendered arrowheads keep their natural font aspect ratio and stroke thickness while the shafts span the label width via tiled extenders

#### Scenario: Double and maps-to labeled arrows assemble matching shaft extenders
- **WHEN** `\overset{label}{\Rightarrow}`, `\overset{label}{\Leftrightarrow}`, or `\overset{label}{\mapsto}` is laid out and rendered
- **THEN** the renderer joins unscaled arrow heads or vertical bars with matching single (`\u{23AF}`) or double (`=`) shaft extenders without horizontally stretching the tips

### Requirement: Unscaled piece assembly for over- and under-arrow accents
When laying out and rendering over- or under-arrow accents (`\vec`, `\overrightarrow`, `\overleftarrow`, `\overleftrightarrow`, `\underrightarrow`, `\underleftarrow`, `\underleftrightarrow`, `\overleftharpoon`, `\overrightharpoon`, `\underleftharpoon`, `\underrightharpoon`, and double-arrow accents), the renderer SHALL assemble unscaled heads/caps and shaft extenders over wide bases and render an unscaled natural or shaft-clipped glyph over narrow bases.

#### Scenario: Multi-character arrow accents extend shafts without distorting arrowheads
- **WHEN** `\overleftarrow{xyz}`, `\overleftrightarrow{xyz}`, `\overleftharpoon{xyz}`, or `\underrightharpoon{xyz}` is laid out and rendered to SVG, PNG, and EMF
- **THEN** the accent spans the base expression using unscaled heads/barbs and tiled `\u{23AF}` extenders rather than horizontal outline scaling

#### Scenario: Narrow single-character arrow accents avoid horizontal arrowhead compression
- **WHEN** `\vec{i}` or `\overaccent{⇔}{x}` is laid out and rendered
- **THEN** the drawn arrowhead is never horizontally compressed below its natural proportions, and hollow double-arrow accents preserve their transparent interior across PNG, SVG, and EMF

### Requirement: Seamless union rasterization for piece-assembled symbols
When rasterizing equations or scaled palette alpha masks composed of overlapping glyph pieces or clipped polygons (including stretchy arrows, integrals, fences, and accents), the rasterizer SHALL unite overlapping coverage rather than adding overlaps so shrunk thumbnails and previews render with uniform stroke brightness and no dark pinholes or bright seams.

#### Scenario: Shrunk palette arrow thumbnails render uniform shafts without overlap blotches
- **WHEN** a labeled arrow template (such as `\overset{#?}{\rightarrow}`, `\overset{#?}{\Rightarrow}`, or `\overset{#?}{\rightleftarrows}`) is rasterized into a compact `40x26` palette alpha mask at `17` px em
- **THEN** pixel coverage along the horizontal shaft remains uniform across cap-to-extender and extender-to-extender joins without doubled bright spots or dark gaps

#### Scenario: Assembled integral symbols join smoothly at palette and preview scales
- **WHEN** an integral symbol (`\int`, `\iint`, `\oint`, `\oiint`) assembled from vertical pieces is rasterized both at palette thumbnail scale (`40x26`) and at full preview scale
- **THEN** the stem joins render cleanly with uniform stroke density and zero bright overlap knots or subpixel breaks

### Requirement: Directional contour integral assembly
The shared renderer SHALL assemble clockwise and anticlockwise contour integrals from vertical body pieces and a separate directional ring. The ring SHALL remain centered on the math axis as the body height changes.

#### Scenario: Plain and directional contour integrals remain distinguishable
- **WHEN** `\oint`, `\varointclockwise`, and `\ointctrclockwise` are rendered together on the canvas or in SVG, PNG, or EMF previews
- **THEN** the plain loop has no arrowhead and the other loops indicate clockwise and anticlockwise travel respectively
- **AND** the hollow areas of the loops remain visible around the integral stem

#### Scenario: Direction and limit placement survive assembly
- **WHEN** either directional contour integral is rendered with an explicit side or stacked limit
- **THEN** the assembled sign shows its direction and the limit remains at the requested placement

#### Scenario: Extended integral bodies maintain continuous stems
- **WHEN** an integral sign is assembled at a height that requires vertical extenders
- **THEN** the extenders meet the body pieces with continuous stem width and the joins have no visible gaps

### Requirement: Contour integral ink fits its layout box
The layout engine SHALL reserve horizontal space for the full contour integral ink, including the loop and any arrowhead. The canvas operator hit region SHALL cover that ink.

#### Scenario: Wide contour loops fit their allocated space
- **WHEN** double and triple contour integrals are laid out next to other operators or operands
- **THEN** the loops fit their own operator boxes and do not consume space allocated to adjacent nodes

### Requirement: Unified extensible arrow classification across OMML, MTEF, rendering, and editor navigation
All supported extensible and labeled arrows (including `↤`, `⟼`, and `⟻` alongside standard single, double, harpoon, and opposing arrows) SHALL share one canonical arrow classification across OMML encoding/decoding, MTEF encoding, layout rendering, and editor caret-stop navigation.

#### Scenario: Maps-to and long arrows preserve extensible labeled arrow semantics in OMML and MTEF
- **WHEN** a labeled arrow equation using `↤`, `⟼`, or `⟻` with overscript or underscript labels is converted to OMML or MTEF and roundtripped
- **THEN** OMML encoding/decoding, MTEF encoding, and layout rendering all classify it as an extensible labeled arrow rather than falling back to an unstretched base operator

#### Scenario: Editor caret stops match renderer arrow and accent classifications
- **WHEN** the user navigates through a labeled arrow, decorative under/over accent, evaluation bar, or big operator in the visual equation editor
- **THEN** caret-stop placement and deletion behavior follow the same structural classification used by the layout engine without diverging for newly added symbols
