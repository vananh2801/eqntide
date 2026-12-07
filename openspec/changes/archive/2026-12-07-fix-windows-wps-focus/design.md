# Design

## Context

The WGPU and software runner creates a hidden window. Windows can ignore a focus request before the first frame makes that window visible. The WPS add-ins and the installer's Launch EqnTide option both reach this desktop startup path.

## Decisions

On the first frame, show the native window and then request keyboard focus on Windows. Use the runner's existing first-show flag to execute this sequence once. An already-open editor continues to handle WPS activation through the existing window request.

## Risks / Trade-offs

Requesting focus again on later repaints could interrupt typing in another application. The regression test checks the order of show and activation and verifies that successive repaints do not repeat either operation.
