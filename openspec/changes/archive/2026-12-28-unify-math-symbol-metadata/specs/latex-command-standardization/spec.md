# Spec Delta

## ADDED Requirements

### Requirement: Cross-backend metadata parity for big operators, limit functions, and LaTeX aliases
Every supported big operator (including `∱`, `⨃`, `⨄`, `⨅`, and `⨆`), limit function (including `limsup` and `liminf`), and LaTeX alias SHALL resolve from one canonical metadata inventory across LaTeX parsing, MathML-to-LaTeX serialization, OMML conversion, MTEF conversion, and desktop authoring validation.

#### Scenario: Extended big operators convert consistently across LaTeX, OMML, MTEF, and editor navigation
- **WHEN** an equation contains `\bigsqcup_{i=1}^{n} A_i`, `\biguplus_{i=1}^{n} A_i`, or a clockwise integral `∱` with bounds
- **THEN** LaTeX parsing, OMML encoding, MTEF encoding, MathML-to-LaTeX serialization, and editor operand/limit navigation all classify the operator consistently as a big operator without backend-specific omissions

#### Scenario: Limit superior and limit inferior behave consistently in MathML-to-LaTeX large-operator checks
- **WHEN** an equation containing `\limsup_{n \to \infty} a_n` or `\liminf_{n \to \infty} a_n` is converted to MathML and serialized back to LaTeX
- **THEN** `to_latex` preserves limit-operator placement and serializes `\limsup` and `\liminf` consistently with `\lim`, `\min`, and `\max`

#### Scenario: Desktop authoring validation matches engine delimiter, command-arity, and alphabet metadata
- **WHEN** desktop validation evaluates braced specialized-alphabet commands, required command arguments, or `\left`/`\right` fence delimiters
- **THEN** validation accepts and rejects the exact same delimiter set, command arities, and alphabet characters defined by the engine metadata without drifting from LaTeX parsing
