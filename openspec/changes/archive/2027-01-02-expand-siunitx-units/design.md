# Design

## Context

The parser and completion share a macro-generated unit table. Hour and tesla already use h and T.

## Goals / Non-Goals

Keep unit symbols local. No general currency, time conversion or quantity arithmetic.

## Decisions

Extend the existing table so both named and literal input share validation. Resolve a complete known symbol first and require a unit after each named prefix.

## Risks / Trade-offs

Prefix collisions can change existing input. Exercise single symbols and prefixed units side by side in the inventory matrix.
