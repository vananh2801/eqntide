//! Symbols conversion stages.

const OPERATOR_EXPORT_OVERRIDES: &[(&str, &str, &str)] = &[
    ("′", "prime", "'"),
    ("″", "dprime", "''"),
    ("‴", "trprime", "'''"),
    ("°", "degree", "^\\circ"),
];

const IDENTIFIER_EXPORT_OVERRIDES: &[(&str, &str, &str)] = &[
    ("ο", "omicron", "o"),
    ("Α", "Alpha", "A"),
    ("Β", "Beta", "B"),
    ("Χ", "Chi", "X"),
    ("Ε", "Epsilon", "E"),
    ("Η", "Eta", "H"),
    ("Ι", "Iota", "I"),
    ("Κ", "Kappa", "K"),
    ("Μ", "Mu", "M"),
    ("Ν", "Nu", "N"),
    ("Ο", "Omicron", "O"),
    ("Ρ", "Rho", "P"),
    ("Τ", "Tau", "T"),
    ("Ζ", "Zeta", "Z"),
];

/// Return the exported spelling shared by LaTeX serialization and catalog tooltips.
pub(crate) fn symbol_export_override(source: &str) -> Option<&'static str> {
    let command = source.strip_prefix('\\')?;
    OPERATOR_EXPORT_OVERRIDES
        .iter()
        .chain(IDENTIFIER_EXPORT_OVERRIDES)
        .find_map(|&(_, name, latex)| (name == command).then_some(latex))
}

/// Internal conversion stage helper.
pub(super) fn map_accent(text: &str) -> Option<&'static str> {
    match text.trim() {
        "^" | "\u{02C6}" => Some("\\widehat"),
        "~" | "\u{02DC}" => Some("\\widetilde"),
        "¯" | "-" | "_" => Some("\\overline"),
        "→" => Some("\\overrightarrow"),
        "." | "\u{02D9}" => Some("\\dot"),
        ".." | "\u{00A8}" => Some("\\ddot"),
        "°" | "\u{02DA}" | "\u{030A}" => Some("\\mathring"),
        "⃛" => Some("\\dddot"),
        "⃜" => Some("\\ddddot"),
        "←" => Some("\\overleftarrow"),
        "↔" => Some("\\overleftrightarrow"),
        "⇀" => Some("\\overrightharpoon"),
        "↼" => Some("\\overleftharpoon"),
        "ˇ" | "\u{030C}" => Some("\\check"),
        "˘" => Some("\\breve"),
        "´" => Some("\\acute"),
        "`" => Some("\\grave"),
        "⏜" | "⌒" => Some("\\wideparen"),
        "⏞" => Some("\\overbrace"),
        "⎴" => Some("\\overbracket"),
        _ => None,
    }
}

/// Internal conversion stage helper.
pub(super) fn map_under_accent(text: &str) -> Option<&'static str> {
    Some(match text.trim() {
        "¯" | "_" | "―" | "̲" => "\\underline",
        "." | "˙" => "\\underdot",
        "¨" => "\\underddot",
        "⃛" => "\\underdddot",
        "⃜" => "\\underddddot",
        "^" | "ˆ" => "\\underhat",
        "~" | "˜" => "\\undertilde",
        "ˇ" | "\u{030C}" => "\\undercheck",
        "˘" => "\\underbreve",
        "°" | "\u{02DA}" | "\u{030A}" => "\\underring",
        "→" => "\\underrightarrow",
        "←" => "\\underleftarrow",
        "↔" => "\\underleftrightarrow",
        "⇀" | "⇁" => "\\underrightharpoon",
        "↼" | "↽" => "\\underleftharpoon",
        "⏝" | "⌣" => "\\underparen",
        "⏟" => "\\underbrace",
        "⎵" => "\\underbracket",
        _ => return None,
    })
}

/// Internal conversion stage helper.
pub(super) fn map_fence_delimiter(delim: &str, is_open: bool) -> String {
    let trimmed = delim.trim();
    if trimmed.is_empty() {
        return if is_open {
            "\\left.".into()
        } else {
            "\\right.".into()
        };
    }
    let command = match trimmed {
        "{" => "\\{",
        "}" => "\\}",
        "|" => "|",
        "[" => "[",
        "]" => "]",
        "(" => "(",
        ")" => ")",
        "‖" | "∥" => "\\Vert",
        "⟨" | "〈" => "\\langle",
        "⟩" | "〉" => "\\rangle",
        "⌊" => "\\lfloor",
        "⌋" => "\\rfloor",
        "⌈" => "\\lceil",
        "⌉" => "\\rceil",
        "⟦" | "〚" => "\\llbracket",
        "⟧" | "〛" => "\\rrbracket",
        "⦗" => "\\lgroup",
        "⦘" => "\\rgroup",
        _ => trimmed,
    };
    if is_open {
        format!("\\left{command} ")
    } else {
        format!(" \\right{command}")
    }
}

/// Internal conversion stage helper.
pub(super) fn map_operator(op: &str) -> Option<&'static str> {
    if let Some(&(_, _, latex)) = OPERATOR_EXPORT_OVERRIDES
        .iter()
        .find(|&&(glyph, _, _)| glyph == op)
    {
        return Some(latex);
    }
    match op {
        "±" => Some(" \\pm "),
        "∓" => Some(" \\mp "),
        "×" => Some(" \\times "),
        "÷" => Some(" \\div "),
        "⋅" => Some(" \\cdot "),
        "≤" => Some(" \\leq "),
        "≥" => Some(" \\geq "),
        "≠" => Some(" \\neq "),
        "≈" => Some(" \\approx "),
        "≡" => Some(" \\equiv "),
        "∈" => Some(" \\in "),
        "∉" => Some(" \\notin "),
        "⊂" => Some(" \\subset "),
        "⊃" => Some(" \\supset "),
        "⊆" => Some(" \\subseteq "),
        "⊇" => Some(" \\supseteq "),
        "∪" => Some(" \\cup "),
        "∩" => Some(" \\cap "),
        "∖" | "\\" => Some(" \\setminus "),
        "∞" => Some("\\infty "),
        "∂" => Some("\\partial "),
        "∇" => Some("\\nabla "),
        "→" => Some(" \\rightarrow "),
        "←" => Some(" \\leftarrow "),
        "↔" => Some(" \\leftrightarrow "),
        "⇒" => Some(" \\Rightarrow "),
        "⇐" => Some(" \\Leftarrow "),
        "⇔" => Some(" \\Leftrightarrow "),
        "∴" => Some(" \\therefore "),
        "∵" => Some(" \\because "),
        "∽" => Some(" \\backsim "),
        "⫽" => Some(" \\parallel "),
        "∼" => Some(" \\sim "),
        "≅" => Some(" \\cong "),
        "√" => Some("\\surd "),
        "∀" => Some("\\forall "),
        "∃" => Some("\\exists "),
        "∄" => Some("\\nexists "),
        "¬" => Some("\\neg "),
        "…" => Some("\\ldots "),
        "⋯" => Some("\\cdots "),
        "⋮" => Some("\\vdots "),
        "⋱" => Some("\\ddots "),
        "⁗" => Some("^{(4)}"),
        "∠" => Some(" \\angle "),
        "⊥" => Some(" \\perp "),
        "∥" => Some(" \\parallel "),
        "{" => Some("\\{"),
        "}" => Some("\\}"),
        "%" => Some("\\%"),
        "&" => Some("\\&"),
        "_" => Some("\\_"),
        _ => None,
    }
}

/// Internal conversion stage helper.
pub(super) fn map_greek_or_symbol(text: &str) -> Option<&'static str> {
    if let Some(&(_, _, latex)) = IDENTIFIER_EXPORT_OVERRIDES
        .iter()
        .find(|&&(glyph, name, _)| glyph == text || name == text)
    {
        return Some(latex);
    }
    match text {
        "α" | "alpha" => Some("\\alpha"),
        "β" | "beta" => Some("\\beta"),
        "γ" | "gamma" => Some("\\gamma"),
        "δ" | "delta" => Some("\\delta"),
        "ε" | "varepsilon" => Some("\\varepsilon"),
        "ϵ" | "epsilon" => Some("\\epsilon"),
        "ζ" | "zeta" => Some("\\zeta"),
        "η" | "eta" => Some("\\eta"),
        "θ" | "theta" => Some("\\theta"),
        "ϑ" | "vartheta" => Some("\\vartheta"),
        "ι" | "iota" => Some("\\iota"),
        "κ" | "kappa" => Some("\\kappa"),
        "ϰ" | "varkappa" => Some("\\varkappa"),
        "λ" | "lambda" => Some("\\lambda"),
        "μ" | "mu" => Some("\\mu"),
        "ν" | "nu" => Some("\\nu"),
        "ξ" | "xi" => Some("\\xi"),
        "π" | "pi" => Some("\\pi"),
        "ϖ" | "varpi" => Some("\\varpi"),
        "ρ" | "rho" => Some("\\rho"),
        "ϱ" | "varrho" => Some("\\varrho"),
        "σ" | "sigma" => Some("\\sigma"),
        "ς" | "varsigma" => Some("\\varsigma"),
        "τ" | "tau" => Some("\\tau"),
        "υ" | "upsilon" => Some("\\upsilon"),
        "φ" | "varphi" => Some("\\varphi"),
        "ϕ" | "phi" => Some("\\phi"),
        "χ" | "chi" => Some("\\chi"),
        "ψ" | "psi" => Some("\\psi"),
        "ω" | "omega" => Some("\\omega"),

        "Γ" | "Gamma" => Some("\\Gamma"),
        "Δ" | "Delta" => Some("\\Delta"),
        "Θ" | "Theta" => Some("\\Theta"),
        "Λ" | "Lambda" => Some("\\Lambda"),
        "Ξ" | "Xi" => Some("\\Xi"),
        "Π" | "Pi" => Some("\\Pi"),
        "Σ" | "Sigma" => Some("\\Sigma"),
        "Υ" | "Upsilon" => Some("\\Upsilon"),
        "Φ" | "Phi" => Some("\\Phi"),
        "Ψ" | "Psi" => Some("\\Psi"),
        "Ω" | "Omega" => Some("\\Omega"),

        "∞" | "infty" => Some("\\infty"),
        _ => None,
    }
}
