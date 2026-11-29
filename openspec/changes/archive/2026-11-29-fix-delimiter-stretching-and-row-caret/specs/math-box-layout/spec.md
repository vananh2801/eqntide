# Spec Delta

## ADDED Requirements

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
