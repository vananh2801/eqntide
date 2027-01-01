# Design

## Context

The measurement scanner currently formats a single bounded decimal and unit. The TikZ vocabulary already has range commands.

## Goals / Non-Goals

Reuse the number and unit formatters for each member. Keep English package defaults regardless of desktop locale. Custom separator options and open ranges are outside this subset.

## Decisions

Scale uncertainty digits as strings so trailing zeros survive. Parse local keys once per command. Format the unit once and bound repeated expansion. Use explicit editable text separators. Count completed arguments for unit suggestions and canonicalize legacy names through the alias table.

## Risks / Trade-offs

Repeated units amplify input. Enforce a list length and output bound before joining values. Verify source gaps and decimal punctuation on return trips.
