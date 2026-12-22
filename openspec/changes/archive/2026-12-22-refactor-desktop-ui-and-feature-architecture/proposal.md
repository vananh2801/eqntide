# Proposal

## Why

Desktop features now share interaction patterns that are still implemented in individual views. Shortcut controls import a Settings tooltip helper, five modals coordinate focus separately, and rendering code sits alongside preference writes and keyboard capture.

## What Changes

- Group reusable controls, cards, scrolling affordances and modal utilities by responsibility under `apps/desktop/src/ui/`.
- Separate presentation from preference updates, shortcut capture and other feature actions. Group related shell, batch, palette, About and dialog files under `app/`.
- Keep shared window state in `App` and keep feature-specific behavior with its owner.
- Preserve appearance, layout, interaction timing, localization, persistence and existing test entry points. Document the new module boundaries and verify each migration independently.

## Capabilities

### New Capabilities

None. This change reorganizes existing desktop code.

### Modified Capabilities

None. Existing desktop requirements and scenarios remain the acceptance criteria. The change uses `skip_specs: true`.

## Impact

Changes are confined to desktop internals, their tests and architecture documentation. The standalone notification window may adopt shared controls while retaining its window and clipboard lifecycle. Public APIs, persisted formats, bridge protocols, platform support and dependencies remain unchanged.
