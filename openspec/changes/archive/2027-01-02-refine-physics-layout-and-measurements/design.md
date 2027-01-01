# Design
## Context
Hat contours share the same layout path across rendered outputs. Measurement options are local to the scanner.
## Goals / Non-Goals
Keep existing TeX input and default output. Avoid global font changes and arbitrary TeX evaluation.
## Decisions
Use em-scaled clearance and bounded rise. Keep decimals as digit strings to avoid binary rounding. Extend the existing provider fixtures and compare structural output without relying on embedded LaTeX.
## Risks / Trade-offs
Extra height can affect nested layouts. Check scripts and fractions. Support a bounded subset of formatting keys and reject unsupported combinations.
