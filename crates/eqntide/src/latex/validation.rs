//! LaTeX command metadata for validation and completion.

use crate::symbols::commands::canonical_command;

/// Maximum nesting depth for LaTeX input.
pub const MAX_DEPTH: usize = 64;

/// Style declarations that can appear at the start of a group.
pub const STYLE_DECLARATIONS: &[&str] = &["textstyle", "displaystyle"];

const COMPLETION_FENCES: &[&str] = &[
    "(",
    "[",
    "|",
    ".",
    r"\{",
    r"\Vert",
    r"\langle",
    r"\lfloor",
    r"\lceil",
    r"\llbracket",
];
const LITERAL_FENCES: &str = "()[]|./<>⟨⟩⌊⌋⌈⌉⟦⟧‖";

/// Validation rules for a command's braced arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandArguments {
    /// No special braced-argument validation.
    None,
    /// A required text argument, allowing space-only content.
    Text,
    /// A required, nonblank argument interpreted literally.
    Literal,
    /// A required math argument that is validated recursively.
    Math,
    /// A style declaration with a body supplied by a group or a braced argument.
    StyleDeclaration,
    /// A required argument restricted to a specific alphabet.
    Alphabet(SpecializedAlphabet),
    /// Required literal notation and a required math body.
    Enclosure,
    /// A square root with optional bracketed degree and a radicand.
    Root,
    /// The scanner checks up to this many math arguments when they are braced.
    MathIfBraced(usize),
}

impl CommandArguments {
    /// Number of non-empty braced arguments enforced by input validation.
    pub fn required_arity(self) -> usize {
        match self {
            Self::Text
            | Self::Literal
            | Self::Math
            | Self::StyleDeclaration
            | Self::Alphabet(_) => 1,
            Self::Enclosure => 2,
            Self::None | Self::Root | Self::MathIfBraced(_) => 0,
        }
    }
}

/// Input alphabets for the specialized math font commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecializedAlphabet {
    /// Uppercase letters and lowercase k.
    DoubleStruck,
    /// Uppercase letters and lowercase l.
    Calligraphic,
    /// Uppercase and lowercase letters.
    Script,
    /// Uppercase and lowercase letters.
    Fraktur,
}

impl SpecializedAlphabet {
    /// MathML mathvariant corresponding to the command.
    pub(crate) fn mathvariant(self) -> &'static str {
        match self {
            Self::DoubleStruck => "double-struck",
            Self::Calligraphic | Self::Script => "script",
            Self::Fraktur => "fraktur",
        }
    }

    /// Whether every character belongs to this input alphabet.
    pub fn accepts(self, text: &str) -> bool {
        text.chars().all(|ch| match self {
            Self::DoubleStruck => ch.is_ascii_uppercase() || ch == 'k',
            Self::Calligraphic => ch.is_ascii_uppercase() || ch == 'l',
            Self::Script | Self::Fraktur => ch.is_ascii_alphabetic(),
        })
    }
}

/// Look up a specialized alphabet by its LaTeX command name.
pub fn specialized_alphabet(name: &str) -> Option<SpecializedAlphabet> {
    match name {
        "mathbb" => Some(SpecializedAlphabet::DoubleStruck),
        "mathcal" => Some(SpecializedAlphabet::Calligraphic),
        "mathscr" => Some(SpecializedAlphabet::Script),
        "mathfrak" => Some(SpecializedAlphabet::Fraktur),
        _ => None,
    }
}

/// Look up the input validation rules for a LaTeX command name.
pub fn command_arguments(name: &str) -> CommandArguments {
    if let Some(alphabet) = specialized_alphabet(name) {
        return CommandArguments::Alphabet(alphabet);
    }
    match name {
        "text" => CommandArguments::Text,
        "hspace" => CommandArguments::Literal,
        "mathrm" | "mathbf" | "mathit" | "boldsymbol" | "operatorname" | "mathord" => {
            CommandArguments::Math
        }
        "enclose" => CommandArguments::Enclosure,
        "sqrt" => CommandArguments::Root,
        "frac" | "dfrac" | "tfrac" | "binom" | "dbinom" | "tbinom" | "overset" | "underset" => {
            CommandArguments::MathIfBraced(2)
        }
        "underline" | "overline" | "slashed" | "bm" | "symbf" | "mathsf" | "texttt" | "textit"
        | "textbf" => CommandArguments::MathIfBraced(1),
        _ if STYLE_DECLARATIONS.contains(&name) => CommandArguments::StyleDeclaration,
        _ => CommandArguments::None,
    }
}

/// Inspect the unfinished unit slot, allowing optional measurement keys.
pub fn is_unit_argument(before: &str, implicit: bool) -> bool {
    // Skip closed exponent groups inside the active unit expression.
    let mut depth = 0;
    let Some(open) = before
        .rmatch_indices(['{', '}'])
        .find_map(|(index, delimiter)| {
            if delimiter == "}" {
                depth += 1;
            } else if depth == 0 {
                return Some(index);
            } else {
                depth -= 1;
            }
            None
        })
    else {
        return false;
    };
    let mut head = before[..open].trim_end();
    let mut completed = 0;
    while completed < 2 && head.ends_with('}') {
        completed += 1;
        let Some((prefix, _)) = head.rsplit_once('{') else {
            return false;
        };
        head = prefix.trim_end();
    }
    if head.ends_with(']') {
        let Some((prefix, _)) = head.rsplit_once('[') else {
            return false;
        };
        head = prefix.trim_end();
    }
    let name = match head.rsplit_once('\\') {
        Some((prefix, name)) if !prefix.ends_with('\\') => name,
        None if implicit => head,
        _ => return false,
    };
    matches!(
        (canonical_command(name), completed),
        ("qty" | "qtylist", 1) | ("qtyrange", 2) | ("unit", 0)
    )
}

/// Read the fence delimiter token at the start of LaTeX source.
///
/// Escaped control words and control symbols are consumed as a unit so syntax
/// validation can leave their interpretation to the parser.
pub fn fence_delimiter_token(source: &str) -> Option<&str> {
    let mut chars = source.char_indices();
    let (_, ch) = chars.next()?;
    if ch == '\\' {
        let (_, next) = chars.next()?;
        let end = if next.is_ascii_alphabetic() {
            chars
                .find(|&(_, ch)| !ch.is_ascii_alphabetic())
                .map_or(source.len(), |(idx, _)| idx)
        } else {
            1 + next.len_utf8()
        };
        Some(&source[..end])
    } else {
        LITERAL_FENCES
            .contains(ch)
            .then(|| &source[..ch.len_utf8()])
    }
}

/// Whether the source starts with a fence token used in completion recipes.
pub fn has_completion_fence_delimiter(source: &str) -> bool {
    fence_delimiter_token(source).is_some_and(|token| COMPLETION_FENCES.contains(&token))
}
