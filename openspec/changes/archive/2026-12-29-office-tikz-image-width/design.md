## Context

Office measures shapes in points. Desktop currently sends the natural dimensions of the PNG.

## Goals / Non-Goals

Keep placement width independent of TeX rendering, preview zoom and standalone exports. Leave Toggle unchanged.

## Decisions

Send an optional positive width in points through the session snapshot. Read section geometry from the insertion range and picture width from the selected object. Convert to centimeters at the UI boundary. Track width separately from the render cache key. Scale the rendered height proportionally on Save.

## Risks / Trade-offs

A narrow cell may be smaller than the requested image. Respect page-based sizing there. If a host cannot report geometry, use the natural width.

## Migration Plan

Upgrade the add-ins, bridge and desktop together to enable initial sizing. The optional field preserves compatibility with older clients.
