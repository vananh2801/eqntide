# Design

## Context

On the Windows 10 VM, Word reports selection type 8 and a one-character body range after a drag with Square wrapping. The picture retains its alternative text. Its anchor can share a paragraph with unrelated diagrams.

## Goals / Non-Goals

Support Word floating pictures while retaining the inline path and bridge sizes. Arbitrary drawing groups, cropping and custom wrap contours are outside this change.

## Decisions

- Dispatch explicit shape selections before looking for inline objects or scanning text. Read the selected picture's tag directly because anchor XML can describe other pictures.
- Use a marked floating source box so users can read, edit and move code without inserting it into the anchor paragraph. Require one complete block before replacing a box.
- Revalidate the document, source and anchor after bridge calls. Stage the new shape with the same layout and check it before deleting the source. Remove incomplete replacements on failure.

## Risks / Trade-offs

- Word can reset offsets when wrapping changes. Apply wrapping and reference frames before alignment or offsets, then compare the resulting placement on the VM.
- A source box may occupy more space than the diagram. Allow it to grow for readable code and restore the compiled size on return.

## Migration Plan

Rebuild the Word template and test with a backup of the installed copy. Restoring that copy rolls back the VBA change. Documents retain normal Word shapes and text.
