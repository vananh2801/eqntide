## ADDED Requirements

### Requirement: Optional active-region underline joined to the canvas caret
When the active-region underline setting is enabled, the Equation Canvas SHALL paint a horizontal bar along the bottom edge of the active insertion region, joined to the vertical caret bar, matching the active caret color and blink visibility. The canvas SHALL omit the underline inside empty placeholders, during active selections, and when the setting is disabled.

#### Scenario: Underline joins vertical caret across main row and nested slots
- **WHEN** active-region underline is enabled and a non-placeholder caret sits on a row or nested slot with no active selection
- **THEN** a horizontal bar is painted along the active region's bottom edge spanning its horizontal content bounds (including the caret's x position) in the active caret color (`caret` or `text_caret`)
- **AND** when the caret is inside `<mtext>` on a row containing `\dfrac{1}{2}`, the underline spans the full enclosing row width
- **AND** when the caret sits inside the trailing body `<mrow>` of a big-operator template such as `\bigcup_{i} f(x)+2` on a row containing `\dfrac{12x}{2}`, both the caret vertical band and horizontal underline climb through transparent non-fence `<mrow>` wrappers to span the enclosing row width and height

#### Scenario: Underline inside non-empty radical excludes radical sign
- **WHEN** active-region underline is enabled and the caret sits inside a non-empty `\sqrt{1x}`
- **THEN** the horizontal bar spans only the radicand children's horizontal bounds without extending under the `√` stem

#### Scenario: Underline suppressed for disabled setting, empty placeholders, selections, and idle blink
- **WHEN** active-region underline is disabled (default), the caret sits in an empty placeholder (`□`), an active selection exists, or the caret is hidden/blinking off
- **THEN** no horizontal active-region underline is painted and idle CPU repaint scheduling remains unchanged
