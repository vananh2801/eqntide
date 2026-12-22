# Design

## Context

See proposal.md for motivation. The desktop already has theme tokens, an App-independent UI layer and feature methods on App. The migration keeps that direction. Tests use App methods, module imports, egui IDs and rendered geometry as observation points.

## Goals / Non-Goals

Shared controls should have one owner. A developer adding an option should be able to supply localized labels, selection and enabled state without importing another view. A developer changing a preference side effect should find it in the feature that owns the change.

Keep shared window state in App. Exclude a new state framework, a separate UI crate, renderer changes, wholesale editor restructuring and changes to settings formats or user-visible behavior.

## Decisions

### 1. Organize reusable controls by responsibility

Both app/ and dialog/ may call ui/. Shared UI may use theme tokens, egui, icons and local interaction state. Pass display values and return responses or a changed selection. Keep translation lookup, domain types, command dispatch and persistence with callers. Passing App into a widget would couple standalone dialogs to editor state.

| Current source under src/ | Destination | Responsibility |
| --- | --- | --- |
| ui/widgets.rs | ui/buttons.rs | Primary, standard, compact, icon, back and split actions |
| ui/widgets.rs | ui/controls.rs | Selection style, accent borders, disabled opacity, checkboxes and level controls |
| ui/widgets.rs and app/settings_ui.rs | ui/cards.rs and ui/controls.rs | Full-width card and selectable options with caller-controlled wrapping |
| app/settings_ui.rs | ui/tooltip.rs | Identical enabled and disabled descriptions |
| ui/widgets.rs | ui/layout.rs and ui/scroll.rs | Separators and horizontal overflow painting respectively |
| ui/modal.rs | ui/modal/{mod,frame,focus,actions}.rs | Shared presentation, focus bookkeeping and action rows |

Keep icons, SVG and themed scrolling in their existing modules. Retire widgets.rs after migrating consumers. Avoid a permanent forwarding module that leaves two import paths. Keep small related helpers together. Extract popup presentation only where callers share geometry and behavior. A single popup controller would entangle caret anchoring, IME avoidance, pin placement and save-menu dismissal.

### 2. Group features while retaining narrow App methods

A directory move alone leaves state transitions embedded in rendering. Extract named actions for multi-step effects and retain the frame order of calls. A new global dispatch queue would change timing and require unrelated editor work.

| Current source under app/ | Target under app/ | Boundary |
| --- | --- | --- |
| settings_ui.rs | preferences/{mod,view,appearance,background,persistence}.rs | Apply, sync and flush separately from card rendering. Keep texture loading in app/background.rs |
| shortcuts_ui.rs | preferences/shortcuts/{mod,view,capture,filter}.rs | Capture, reserved-key policy and override updates separate from list drawing |
| batch_*.rs | batch/{mod,view,rows,footer,details,actions,drop,state}.rs | Keep conversion and workers in crate::batch |
| palette_*.rs | palette/{mod,view,ribbon,wheel}.rs | Keep symbol data in crate::palette |
| about_ui.rs | about/{mod,updates,diagnostics}.rs | Keep network and installation operations in crate::update |
| shell.rs | shell/{mod,sidebar,status_bar,footer,window}.rs | Keep frame orchestration in shell/mod.rs and active-tab control selection in shell |
| dialogs.rs | dialogs/{mod,matrix,shortcut_conflict,finish}.rs | Keep decisions and focus restoration with the feature |

Use explicit crate::batch and crate::palette paths or aliases in app/mod.rs and affected tests to avoid shadowing. Review pub(super) after nesting. Expose entry points only as far as their callers require. Preserve existing test-facing names and avoid broad re-exports.

### 3. Share modal mechanics with explicit per-dialog policies

Centralize previous focus lookup, Escape eligibility, navigation, frame construction and focus storage or cleanup. Callers supply stable IDs, dimensions, enabled focus order, primary action and dismissal eligibility. Keep separate paths for early cancellation and closing after drawing. Batch details currently processes Escape during the draw cycle. Forcing all callers to return early could lose its focus restoration.

| Dialog | Behavior to preserve |
| --- | --- |
| Finish | Opening Escape cannot dismiss in the same frame. Busy work gates dismissal. Stop batch owns initial focus while running |
| Matrix | DragValue and open ComboBox keep their keys. Save inserts once |
| Shortcut conflict | Only available actions participate in focus order |
| Batch details | Bounded scrolling and return focus to the invoking control |
| Pin removal | Explicit confirmation required. Escape and backdrop preserve the pin |

Keep native add-in notices independent of the egui modal lifecycle. Their clipboard ownership, keyboard handling and window sizing remain local.

## Risks / Trade-offs

- Changed egui ID hierarchy can reset focus or scroll. Preserve salts, scopes and widget order, then replay pointer and keyboard tests across frames.
- Shared choice rendering can alter wrapping or write settings on hover. Preserve horizontal versus wrapped layout, keep headings tooltip-free and apply effects only on real changes.
- Moving shell controls can expose inactive actions. Verify editor, batch, preferences and About at minimum width in all supported languages.
- A large move can hide regressions. Separate mechanical moves from behavior-preserving extractions and test each group before proceeding.

## Migration Plan

Follow the six phases in tasks.md. Start with a desktop test baseline. Migrate each component with its callers, then group features and shell before touching modal coordination. Compare existing capture and interaction tests against the baseline. Update architecture documentation after the module paths settle. Roll back a failing phase with its caller changes together. No persisted data migration is needed.
