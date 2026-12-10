# EqnTide Wayland file drag integration

Based on smithay-clipboard 0.7.3 from crates.io, MIT licensed. Upstream source and
license are retained. This dependency is excluded from the EqnTide workspace.

The patch adds `src/file_drag.rs`, registers that module in `lib.rs`, and fills
the previously empty data-device drag handlers in `state.rs`. It reuses the
existing Wayland clipboard data device and connection, preserving clipboard and
primary selection handling. No new unsafe blocks are added by this patch.

The optional process-local handler forwards surface-local motion, leave, drop
start, and bounded URI-list payloads. The application captures drop eligibility
at drop start and processes the payload after its nonblocking transfer on the
existing clipboard event queue. No reader thread can outlive the foreign Wayland
display. Only the Copy action is negotiated. Source files are never moved or removed.

Remove this patch when the windowing integration supports Wayland file drops
with current pointer coordinates on the existing connection.
