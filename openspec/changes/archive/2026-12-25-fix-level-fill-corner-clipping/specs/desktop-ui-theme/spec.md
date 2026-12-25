# Spec Delta

## ADDED Requirements

### Requirement: Flush rounded-corner clipping for level-fill controls
All desktop level-fill numeric controls (**Font size** and **Zoom** in the editor footer, and **Overlay opacity** and **Canvas opacity** in **Settings**) SHALL paint their proportional soft-accent left fill so its outer boundary stays strictly flush with the `6px`-rounded neutral track silhouette at every value in the control's range, without protruding outside either the left or right rounded corners when the fill is narrow or nearly full.

#### Scenario: Narrow left fills preserve the track's 6px left corner curvature
- **WHEN** a level-fill control renders a non-minimum value whose proportional fill width is narrower than twice the `6px` corner radius (including widths narrower than `6px`, such as **Font size** `7–11 pt`, **Zoom** `160%`, or **Overlay opacity** `39%`, and widths between `6px` and `12px`, such as **Font size** `12–16 pt` or **Zoom** `170%–180%`)
- **THEN** the rendered fill matches the track's full `6px` top-left and bottom-left corner curvature, terminates vertically at the proportional fill width without clamping to a minimum bar width, and never protrudes outside the track's rounded corners

#### Scenario: Near-full fills remain clipped inside the track's 6px right corners
- **WHEN** a level-fill control renders a value whose unfilled remainder is narrower than the `6px` corner radius (such as **Font size** `67–71 pt`, **Zoom** `390%`, or **Overlay opacity** `99%`)
- **THEN** the rendered fill follows the track's `6px` top-right and bottom-right corner curves up to its proportional horizontal cutoff and never protrudes outside the track's right rounded corners

#### Scenario: Minimum and maximum boundary values match the track cleanly
- **WHEN** a level-fill control renders at its minimum value (**Font size** `6 pt`, **Zoom** `150%`, **Overlay/Canvas opacity** `38%`) or maximum value (**Font size** `72 pt`, **Zoom** `400%`, **Overlay/Canvas opacity** `100%`)
- **THEN** the minimum value paints only the neutral `6px`-rounded track with no accent fill sliver, and the maximum value fills the entire `6px`-rounded track flush on all four corners
