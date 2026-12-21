//! Symbols conversion stages.

// ── Symbol & Command Mapping Tables ──────────────────────────────────────────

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
        "∑" => Some("\\sum "),
        "∏" => Some("\\prod "),
        "∫" => Some("\\int "),
        "∬" => Some("\\iint "),
        "∭" => Some("\\iiint "),
        "∮" => Some("\\oint "),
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
        "′" => Some("'"),
        "″" => Some("''"),
        "‴" => Some("'''"),
        "⁗" => Some("^{(4)}"),
        "°" => Some("^\\circ"),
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
        "ο" | "omicron" => Some("o"),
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

        "Α" | "Alpha" => Some("A"),
        "Β" | "Beta" => Some("B"),
        "Γ" | "Gamma" => Some("\\Gamma"),
        "Δ" | "Delta" => Some("\\Delta"),
        "Ε" | "Epsilon" => Some("E"),
        "Ζ" | "Zeta" => Some("Z"),
        "Η" | "Eta" => Some("H"),
        "Θ" | "Theta" => Some("\\Theta"),
        "Ι" | "Iota" => Some("I"),
        "Κ" | "Kappa" => Some("K"),
        "Λ" | "Lambda" => Some("\\Lambda"),
        "Μ" | "Mu" => Some("M"),
        "Ν" | "Nu" => Some("N"),
        "Ξ" | "Xi" => Some("\\Xi"),
        "Ο" | "Omicron" => Some("O"),
        "Π" | "Pi" => Some("\\Pi"),
        "Ρ" | "Rho" => Some("P"),
        "Σ" | "Sigma" => Some("\\Sigma"),
        "Τ" | "Tau" => Some("T"),
        "Υ" | "Upsilon" => Some("\\Upsilon"),
        "Φ" | "Phi" => Some("\\Phi"),
        "Χ" | "Chi" => Some("X"),
        "Ψ" | "Psi" => Some("\\Psi"),
        "Ω" | "Omega" => Some("\\Omega"),

        "∞" | "infty" => Some("\\infty"),
        _ => None,
    }
}

/// Internal conversion stage helper.
pub(super) fn format_named_function(name: &str) -> Option<&'static str> {
    Some(match name {
        "sin" => "\\sin ",
        "cos" => "\\cos ",
        "tan" => "\\tan ",
        "cot" => "\\cot ",
        "sec" => "\\sec ",
        "csc" => "\\csc ",
        "arcsin" => "\\arcsin ",
        "arccos" => "\\arccos ",
        "arctan" => "\\arctan ",
        "sinh" => "\\sinh ",
        "cosh" => "\\cosh ",
        "tanh" => "\\tanh ",
        "coth" => "\\coth ",
        "ln" => "\\ln ",
        "log" => "\\log ",
        "lg" => "\\lg ",
        "exp" => "\\exp ",
        "lim" => "\\lim ",
        "liminf" | "lim inf" => "\\liminf ",
        "limsup" | "lim sup" => "\\limsup ",
        "min" => "\\min ",
        "max" => "\\max ",
        "inf" => "\\inf ",
        "sup" => "\\sup ",
        "det" => "\\det ",
        "dim" => "\\dim ",
        "gcd" => "\\gcd ",
        "hom" => "\\hom ",
        "ker" => "\\ker ",
        "deg" => "\\deg ",
        "arg" => "\\arg ",
        "Pr" => "\\Pr ",
        _ => return None,
    })
}

/// Internal conversion stage helper.
pub(super) fn is_operatorname_function(name: &str) -> bool {
    matches!(
        name,
        "arccot"
            | "arcsec"
            | "arccsc"
            | "sech"
            | "csch"
            | "arsinh"
            | "arcosh"
            | "artanh"
            | "arcoth"
            | "tg"
            | "ctg"
            | "cotg"
            | "cosec"
            | "lcm"
            | "mod"
            | "sgn"
    )
}

/// Internal conversion stage helper.
pub(super) fn is_named_function(name: &str) -> bool {
    format_named_function(name).is_some() || is_operatorname_function(name)
}
