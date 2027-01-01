# Design

## Context

Physics defines vector macros using bold accents and a flat fraction for starred derivatives. The current scanner already handles starred bold vectors.

## Goals / Non-Goals

Keep the supported derivative argument grammar. Exclude arbitrary package macros and new derivative orders.

## Decisions

Consume a star only for supported commands and reuse the existing style, accent and derivative expansion paths. Generate a slash from the same numerator and denominator. Keep ordinary operators untouched and register each frame once.

## Risks / Trade-offs

Style and grouping can be lost in Office paths. Check source-free bodies and compare each variant with physics.sty.
