# Design

## Context

The wgpu and software paths own a winit runner. Glow uses eframe. All three execute the shared editor. The native runner currently clears its only deadline before checking for an unsolicited exposure.

## Goals / Non-Goals

Protect input latency, stop redundant CPU work and preserve restoration, accessibility, IME, animation and synchronous edit geometry. Keep automatic adapter selection and existing presentation defaults. Avoid a fixed FPS throttle, a new renderer or an unbounded queue.

## Decisions

- Track a requested redraw separately from scheduled work. Only a real UI pass can consume pending UI work. Inactive windows still need background delivery. Preserve egui settling passes because they can finish layout.
- Use proven surface contents on software exposes and retain a full redraw fallback for invalid buffers. Avoid cloning geometry for forced redraws where possible. Keep GPU presentation under the existing backend contract.
- Order keyboard handling before a due zoom refresh. Preserve synchronous canvas geometry and guard texture replacement by the current revision. Avoid asynchronous geometry that could invalidate hit testing.
- Submit interactive zoom saves immediately to a bounded serial writer. Keep atomic file replacement and fence explicit saves and shutdown. Other settings retain their existing semantics.
- Compare matched release measurements and separate processing duration from true screen presentation. Keep AutoNoVsync and the existing vsync override available for comparison.

## Risks / Trade-offs

A lost notification can freeze an inactive window. Exercise overlapping triggers and restore paths. Reused buffers must be invalidated on resize or failure. Test save ordering and worker teardown to prevent stale writes. Physical refresh rates and compositor behavior require corresponding hardware.

## Migration Plan

No data migration. Revert the independent runner, editor or persistence changes if their corresponding regression checks fail.
