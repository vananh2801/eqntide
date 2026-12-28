## Context

Office can provide a raster from a previous layout or just a source tag.

## Goals / Non-Goals

Render fresh pixels once per accepted edit. Leave document updates to explicit save.

## Decisions

Use the session operation and nonblank source to select the existing cancellable preview worker before any PNG decode. Reuse completion identity checks and normal error reporting.

## Risks / Trade-offs

TeX startup takes time and may fail. Keep Stop and retry available. Limit automatic processing to opening an edit with source.

## Migration Plan

No protocol changes. Older clients retain cached previews.
