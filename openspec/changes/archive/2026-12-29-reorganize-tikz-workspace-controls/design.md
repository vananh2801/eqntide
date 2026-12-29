## Context

Two pane titles currently occupy the workspace header while all tools share one footer. Width in Office and the localized Save label compete for space.

## Goals / Non-Goals

Keep editing tools close to each pane, group footer actions and fit the current minimum window size. Preserve rendering, Office transport, export formats and shortcuts.

## Decisions

- Use standard Nunito Medium section titles with matching header heights, right-align Template and right-align a single zoom percentage without minus or plus buttons.
- Keep zoom in the existing preference and use a 20% to 400% range. A click resets zoom and pan. Share the main editor zoom control for drag and wheel steps of 10 percentage points. Use the same step for pointer-anchored Ctrl+wheel.
- Build the Windows desktop as a GUI application in debug and release configurations. Keep the native test harness and CLI output intact. Continue to run TeX tools with CREATE_NO_WINDOW.
- Use selector values as captions and retain localized descriptions on hover.
- Lay out Save first from the right edge, then Preview or Stop. Keep the split menu anchored to its existing button.

## Risks / Trade-offs

Headers consume some canvas height. Check pane alignment, scrollbar bounds, long translations, modal blocking and cancellation at minimum size in both modes.

## Migration Plan

Interpret a saved 25% zoom as the new minimum of 20%. Keep the settings format and Office protocol unchanged.
