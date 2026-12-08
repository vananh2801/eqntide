# Design

## Context

See proposal.md for motivation. The change spans SVG sources, the Python renderer, committed PNGs and manifest, Rust embedding, sidebar metadata, and tests. Inventory checks currently pass because they verify agreement with generator lists rather than actual UI consumption.

The desktop renderer uses `group.icons[0]`. Secondary assignments `square-root-2`, `underline`, and `omega` are therefore unused. `dots` is retained only as an asset and in a test asserting it is not loaded; `file-upload` has no UI caller. All 524 palette SVGs match their catalog and atlas. There are 36 distinct Tabler SVGs: 33 desktop and four ribbon assignments share `file-type-docx`.

## Goals / Non-Goals

**Goals:** Remove the five unused asset chains together and preserve current rendering and conversion behavior.

**Non-Goals:** Redesign navigation, alter catalog symbols, change public APIs, replace the asset pipeline, or introduce a general static usage analyzer.

## Decisions

1. Remove SVG, desktop PNG, generator registration, embedded lookup arm, and manifest entry together. Removing only SVGs breaks regeneration and verification; removing only lookup arms leaves redundant committed assets. Expected inventory becomes 31 distinct Tabler SVGs and 28 desktop PNG entries; four ribbon entries remain.
2. Keep the sidebar's existing slice representation, reducing the three two-icon assignments to their first item. Tighten its existing assignment test to require one icon per group. A scalar-field migration would add unrelated caller and test churn.
3. Regenerate the desktop manifest using the existing renderer after updating its lists, explicitly deleting the five obsolete PNGs because generation does not prune them. Review the diff for unrelated renderer changes; retain unchanged outputs. Keep Office/WPS ribbon outputs identical.
4. Preserve text-only Custom and controls-only Batch empty-state behavior. Reconcile the obsolete `file-upload` requirement through the theme delta. The palette-navigation contract already requires only the first sidebar icon and a text-only Custom button, so it needs no delta.
5. Reuse the existing source-set, hash, sidebar, and UI checks. Strengthen the existing asset inventory check to compare committed desktop PNG stems and manifest keys against generator expectations so stale outputs are caught. Avoid brittle source-text usage tests.

## Risks / Trade-offs

- Same-named palette artwork could be deleted accidentally → Restrict removal to the five files under `sources/tabler/` and their desktop PNGs; leave `sources/palette/` intact.
- Generator agreement alone does not prove runtime usage → Recheck callers before removal and run existing sidebar, Custom, and Batch tests.
- Rendering tools may introduce unrelated output changes → Review generated diffs and preserve all unaffected PNGs and ribbon mirrors.

## Migration Plan

Apply registration and asset changes in one commit, then run asset checks and required repository checks. No user-data migration is needed. Roll back by reverting that commit, restoring sources and derived registrations together.
