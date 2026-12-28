# Design

## Context

WPS Office 12.1.0.30319 reports a floating picture as selection type 8 with a shape ID, anchor and intact alternative text. Anchors can share a paragraph and their ranges can expose neighboring content.

## Goals / Non-Goals

Support floating Writer diagrams and preserve the existing inline path. Grouped drawings, custom wrapping contours and presentation hosts are out of scope.

## Decisions

- Resolve explicit shape selections before inline or text discovery. Capture the ID, story, anchor and source at click time and validate before applying a bridge result.
- Read the individual shape tag to avoid extracting another picture from the anchor paragraph. Use the Word-compatible marked source box for floating conversions.
- Stage the replacement at the anchor and verify content and placement before deleting the original. Keep the bridge session and toggle lifecycle shared with other operations.
- For an insertion point, analyze the story text so block boundaries can fall in different paragraphs. Capture rich content only for the selected block to avoid exporting a whole document as XML.

## Risks / Trade-offs

- WPS may reset alignment on layout changes. Restore relative positioning and offsets last, then verify the result.
- Source boxes need more width than small diagrams. Give them a readable minimum width and return to the compiled dimensions on conversion.

## Migration Plan

Back up the installed Writer scripts, reload WPS with updated scripts and verify the commands on Windows 10. Restore the original scripts for rollback.
