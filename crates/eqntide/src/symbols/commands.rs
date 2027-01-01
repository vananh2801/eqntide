//! Canonical LaTeX control words and their aliases.

const ALIASES: &[(&str, &[&str], Option<&str>, bool)] = &[
    ("leq", &["le"], Some("≤"), true),
    ("geq", &["ge"], Some("≥"), true),
    ("neq", &["ne"], Some("≠"), true),
    ("rightarrow", &["to"], Some("→"), true),
    ("leftarrow", &["gets"], Some("←"), true),
    ("Rightarrow", &["implies"], Some("⇒"), true),
    ("Leftrightarrow", &["iff"], Some("⇔"), true),
    ("wedge", &["land"], Some("∧"), true),
    ("vee", &["lor"], Some("∨"), true),
    ("neg", &["lnot"], Some("¬"), true),
    ("ldots", &["dots"], Some("…"), true),
    (
        "setminus",
        &["smallsetminus", "backslash"],
        Some("∖"),
        false,
    ),
    ("emptyset", &["varnothing"], Some("∅"), true),
    ("vert", &["lvert", "rvert"], Some("|"), false),
    ("Vert", &["lVert", "rVert"], Some("‖"), false),
    ("varointclockwise", &["ointclockwise"], None, true),
    // These names have native argument handling. Normalize only at export.
    ("qtyrange", &["SIrange"], None, false),
    ("qtylist", &["SIlist"], None, false),
    ("qty", &["SI"], None, false),
    ("unit", &["si"], None, false),
    ("metre", &["meter"], None, false),
    ("litre", &["liter"], None, false),
    ("widehat", &["hat"], None, false),
    ("widetilde", &["tilde"], None, false),
    ("overline", &["bar"], None, false),
    ("overrightarrow", &["vec"], None, false),
    ("wideparen", &["overparen", "overgroup"], None, false),
    ("underparen", &["undergroup"], None, false),
    (",", &["thinspace"], None, false),
    (":", &["medspace"], None, false),
    (";", &["thickspace"], None, false),
    ("!", &["negthinspace"], None, false),
];

/// Resolve a control word in native math mode.
pub(crate) fn canonical_command(name: &str) -> &str {
    alias(name).map_or(name, |(canonical, _, _)| canonical)
}

/// Normalize aliases that have the same meaning in the standard parser's delimiter positions.
pub(crate) fn standard_command(name: &str) -> &str {
    alias(name)
        .filter(|&(_, _, standard)| standard)
        .map_or(name, |(canonical, _, _)| canonical)
}

/// Return the operator glyph for a canonical command or its alias.
pub(crate) fn aliased_operator(name: &str) -> Option<&'static str> {
    alias(name)?.1
}

fn alias(name: &str) -> Option<(&'static str, Option<&'static str>, bool)> {
    ALIASES
        .iter()
        .find_map(|&(canonical, aliases, glyph, standard)| {
            (canonical == name || aliases.contains(&name)).then_some((canonical, glyph, standard))
        })
}
