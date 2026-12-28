//! Named mathematical functions, their LaTeX spellings, and limit behavior.

macro_rules! functions {
    ($(($name:literal, $notation:ident $(($word:literal))?, $limits:ident)),+ $(,)?) => {
        /// Known function names, including alternate spellings.
        pub const FUNCTIONS: &[&str] = &[$($name),+];
        const METADATA: &[(&str, Notation, Limits)] = &[
            $(($name, Notation::$notation $( (concat!("\\", $word, " ")) )?, Limits::$limits)),+
        ];
    };
}

functions! {
    ("sin", Direct("sin"), None),
    ("cos", Direct("cos"), None),
    ("tan", Direct("tan"), None),
    ("cot", Direct("cot"), None),
    ("sec", Direct("sec"), None),
    ("csc", Direct("csc"), None),
    ("arcsin", Direct("arcsin"), None),
    ("arccos", Direct("arccos"), None),
    ("arctan", Direct("arctan"), None),
    ("arccot", OperatorName, None),
    ("arcsec", OperatorName, None),
    ("arccsc", OperatorName, None),
    ("sinh", Direct("sinh"), None),
    ("cosh", Direct("cosh"), None),
    ("tanh", Direct("tanh"), None),
    ("coth", Direct("coth"), None),
    ("sech", OperatorName, None),
    ("csch", OperatorName, None),
    ("arsinh", OperatorName, None),
    ("arcosh", OperatorName, None),
    ("artanh", OperatorName, None),
    ("arcoth", OperatorName, None),
    ("tg", OperatorName, None),
    ("ctg", OperatorName, None),
    ("cotg", OperatorName, None),
    ("cosec", OperatorName, None),
    ("log", Direct("log"), None),
    ("ln", Direct("ln"), None),
    ("lg", Native("lg"), None),
    ("exp", Direct("exp"), None),
    ("lim", Direct("lim"), Stacked),
    ("limsup", Direct("limsup"), Stacked),
    ("liminf", Direct("liminf"), Stacked),
    ("lim sup", Direct("limsup"), Stacked),
    ("lim inf", Direct("liminf"), Stacked),
    ("max", Direct("max"), Stacked),
    ("min", Direct("min"), Stacked),
    ("sup", Direct("sup"), Stacked),
    ("inf", Direct("inf"), Stacked),
    ("det", Direct("det"), Extended),
    ("dim", Direct("dim"), None),
    ("ker", Direct("ker"), None),
    ("hom", Native("hom"), None),
    ("deg", Native("deg"), None),
    ("arg", Native("arg"), None),
    ("gcd", Native("gcd"), Extended),
    ("lcm", OperatorName, Extended),
    ("sgn", OperatorName, None),
    ("mod", OperatorName, None),
    ("Pr", Native("Pr"), Extended),
    ("Re", Literal, None),
    ("Im", Literal, None),
}

/// Whether the text is a known function name.
pub fn is_function(text: &str) -> bool {
    FUNCTIONS.contains(&text)
}

/// Whether the function takes limits in MTEF.
pub(crate) fn is_limit_function(text: &str) -> bool {
    metadata(text).is_some_and(|(_, limits)| !matches!(limits, Limits::None))
}

/// Whether the function uses stacked limits in the native LaTeX parser.
pub(crate) fn is_stacked_limit_function(text: &str) -> bool {
    metadata(text).is_some_and(|(_, limits)| matches!(limits, Limits::Stacked))
}

/// The MathML spelling for a native LaTeX function with stacked limits.
pub(crate) fn native_limit_name(command: &str) -> Option<&'static str> {
    METADATA.iter().rev().find_map(|&(name, notation, limits)| {
        let Notation::Direct(latex) = notation else {
            return None;
        };
        (matches!(limits, Limits::Stacked) && latex.trim().strip_prefix('\\') == Some(command))
            .then_some(name)
    })
}

/// Return the exported spelling for a function with a dedicated LaTeX command.
pub(crate) fn format_named_function(text: &str) -> Option<&'static str> {
    match metadata(text)?.0 {
        Notation::Direct(latex) | Notation::Native(latex) => Some(latex),
        _ => None,
    }
}

/// Whether a named function needs a native token in the extension parser.
pub(crate) fn is_native_function(text: &str) -> bool {
    metadata(text).is_some_and(|(notation, _)| matches!(notation, Notation::Native(_)))
}

/// Whether LaTeX uses an explicit `operatorname` wrapper for this function.
pub(crate) fn is_operatorname_function(text: &str) -> bool {
    metadata(text).is_some_and(|(notation, _)| matches!(notation, Notation::OperatorName))
}

/// Whether LaTeX emits a named operator for this function.
pub(crate) fn is_named_function(text: &str) -> bool {
    metadata(text).is_some_and(|(notation, _)| !matches!(notation, Notation::Literal))
}

#[derive(Clone, Copy)]
enum Notation {
    Direct(&'static str),
    Native(&'static str),
    OperatorName,
    Literal,
}

#[derive(Clone, Copy)]
enum Limits {
    None,
    Stacked,
    Extended,
}

fn metadata(text: &str) -> Option<(Notation, Limits)> {
    METADATA
        .iter()
        .find_map(|&(name, notation, limits)| (name == text).then_some((notation, limits)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_full_function_set() {
        for name in [
            "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "arccot",
            "arcsec", "arccsc", "sinh", "cosh", "tanh", "coth", "sech", "csch", "arsinh", "arcosh",
            "artanh", "arcoth", "tg", "ctg", "cotg", "cosec", "log", "ln", "lg", "exp", "lim",
            "limsup", "liminf", "lim sup", "lim inf", "max", "min", "sup", "inf", "det", "dim",
            "ker", "hom", "deg", "arg", "gcd", "lcm", "sgn", "mod", "Pr", "Re", "Im",
        ] {
            assert!(is_function(name), "missing function {name}");
        }
        assert!(!is_function("foo"));
        assert!(!is_function("x"));
    }
}
