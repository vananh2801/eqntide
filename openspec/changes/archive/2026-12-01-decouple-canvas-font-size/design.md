# Design

## Context

See proposal.md for motivation. `request_render` currently passes `self.font_pt` to the interactive renderer. `draw_canvas` scales the resulting point geometry by `self.zoom * 96 / 72`. `caret_font_pt` also derives geometry from the output font size. Office loading assigns the supplied size to `self.font_pt`; save and insertion use that value too.

This design spans preview rendering and interaction geometry, so their shared coordinate system must be decided before implementation.

## Goals / Non-Goals

**Goals:** Establish one preview coordinate system shared by rasterization and editor overlays while preserving document size semantics.

**Non-Goals:** Change Office protocols, stored settings formats, core export rendering, LaTeX source text sizing, or zoom interaction behavior.

## Decisions

### Use a shared fixed preview base of 12 pt

Introduce a narrowly scoped desktop constant and use it for interactive preview rendering and canvas font-dependent geometry. Keep the existing point-to-screen zoom conversion. This matches the existing default output size while avoiding dependency on session metadata.

An alternative is to render at output size and divide the display scale by that size. Reject this because raster quality, hit regions, and overlay calculations would retain unnecessary coupling to output state.

### Keep output font state intact

Retain `self.font_pt`, saved-font dirty tracking, session loading, footer persistence, and output pathways for their current purposes. A font-size change must still make an output edit savable even though it does not resize the canvas. It is acceptable for existing invalidation to request an identical preview; avoiding that render is optional and must not complicate this change.

Removing Office font capture would lose intended insertion sizes and does not satisfy the requirement.

### Audit all preview geometry consumers

Use the fixed base in caret fallback height, script scaling, selection extents, placeholder geometry, and any canvas calculations that currently read the output font size. Keep renderer-produced hit regions and overlays in the same point coordinates. Preserve footer Zoom, Ctrl+Wheel anchoring, and LaTeX source sizing.

## Risks / Trade-offs

- A remaining output-size reference could misalign overlays. Mitigate with geometry checks at widely different output sizes and multiple zoom levels, including fractions, scripts, and placeholders.
- Accidentally changing output rendering could insert equations at 12 pt. Mitigate with session/save and standalone export regression coverage proving selected output sizes remain effective.
- Users with nondefault Font size will see a different preview scale after upgrade. Their saved Zoom remains unchanged and controls magnification as before.

## Migration Plan

No data migration or new dependency is needed. Ship the desktop change with existing settings and session formats. Rollback restores the previous rendering behavior without transforming user data.
