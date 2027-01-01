//! Selective LaTeX fallbacks for TikZ compilation and standalone export.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt::Write as _;

const HEADER: &str = "% EqnTide LaTeX compatibility definitions\n";
const TIKZ_PACKAGES: &[&str] = &[
    "tikz",
    "tikz-cd",
    "pgfplots",
    "circuitikz",
    "tikz-3dplot",
    "tkz-euclide",
    "tkz-base",
    "tkz-tab",
    "tikz-qtree",
    "tikzpeople",
    "tikzsymbols",
    "forest",
    "tcolorbox",
    "chemfig",
];
const CONTOUR_PACKAGES: &[&str] = &["esint", "wasysym", "fdsymbol", "txfonts", "mathabx"];

// Match whole notation tokens by padding each side with a space.
const ENCLOSE_MARK: &str = r"\providecommand{\eqntideEncloseMark}[3]{%
  \csname in@\endcsname{ #1 }{ #2 }\csname ifin@\endcsname #3\fi}
";
const ENCLOSE_TIKZ: &str = r"\tikz[baseline=(eqntide@box.base)]{%
  \node[inner sep=2pt,outer sep=0pt] (eqntide@box) {$#2$};
  \eqntideEncloseMark{box}{#1}{\draw (eqntide@box.south west) rectangle (eqntide@box.north east);}
  \eqntideEncloseMark{roundedbox}{#1}{\draw[rounded corners=1.2pt] (eqntide@box.south west) rectangle (eqntide@box.north east);}
  \eqntideEncloseMark{longdiv}{#1}{\draw (eqntide@box.south west) to[out=135,in=225] (eqntide@box.north west) -- (eqntide@box.north east);}
  \eqntideEncloseMark{circle}{#1}{%
    \pgfpointdiff{\pgfpointanchor{eqntide@box}{south west}}{\pgfpointanchor{eqntide@box}{north east}}%
    \pgfgetlastxy{\eqntideWidth}{\eqntideHeight}%
    \draw (eqntide@box.center) circle[radius={veclen(\eqntideWidth,\eqntideHeight)/2}];}
  \eqntideEncloseMark{horizontalstrike}{#1}{\draw (eqntide@box.west) -- (eqntide@box.east);}
  \eqntideEncloseMark{verticalstrike}{#1}{\draw (eqntide@box.south) -- (eqntide@box.north);}
  \eqntideEncloseMark{updiagonalstrike}{#1}{\draw (eqntide@box.south west) -- (eqntide@box.north east);}
  \eqntideEncloseMark{downdiagonalstrike}{#1}{\draw (eqntide@box.north west) -- (eqntide@box.south east);}
  \eqntideEncloseMark{top}{#1}{\draw (eqntide@box.north west) -- (eqntide@box.north east);}
  \eqntideEncloseMark{bottom}{#1}{\draw (eqntide@box.south west) -- (eqntide@box.south east);}
  \eqntideEncloseMark{left}{#1}{\draw (eqntide@box.north west) -- (eqntide@box.south west);}
  \eqntideEncloseMark{right}{#1}{\draw (eqntide@box.north east) -- (eqntide@box.south east);}
  \eqntideEncloseMark{actuarial}{#1}{\draw (eqntide@box.north west) -- (eqntide@box.north east) -- (eqntide@box.south east);}
  \eqntideEncloseMark{phasorangle}{#1}{\draw ([xshift=2pt]eqntide@box.north west) -- (eqntide@box.south west) -- (eqntide@box.south east);}
}";

macro_rules! marked_math {
    ($drawing:literal) => {
        concat!(
            r"\tikz[baseline=(eqntide@box.base)]{\node[inner sep=1pt,outer sep=0pt] (eqntide@box) {$#1$};",
            $drawing,
            "}"
        )
    };
}

macro_rules! overlaid_strike {
    ($($stroke:literal),+) => {
        concat!(
            r"\mathord{\ooalign{\hfil$#1$\hfil\cr",
            $(r"\hfil$", $stroke, r"$\hfil\cr",)+
            "}}"
        )
    };
}

macro_rules! contour_integral {
    ($integral:literal, $mark:literal) => {
        concat!(
            r"\mathop{\ooalign{\hfil$",
            $integral,
            r"$\hfil\cr\hfil$\scriptscriptstyle ",
            $mark,
            r"$\hfil\cr}}\nolimits"
        )
    };
}

const DEFINITIONS: &[Definition] = &[
    // MathType and OMML commands.
    Definition::new("doubleoverline", 1, r"\overline{\overline{#1}}", &[]),
    Definition::new("doubleunderline", 1, r"\underline{\underline{#1}}", &[]),
    Definition::new("atopfrac", 2, r"\genfrac{}{}{0pt}{}{#1}{#2}", &[]),
    Definition::new("tsfrac", 2, r"\ensuremath{{\scriptstyle #1\!/\!#2}}", &[]),
    Definition::new("overaccent", 2, r"\overset{#1}{#2}", &[]),
    Definition::new("estimates", 0, r"\mathrel{\widehat{=}}", &[]),
    Definition::new(
        "rectangle",
        0,
        r"\mathord{\text{\framebox[0.9em]{\rule{0pt}{0.55ex}}}}",
        &[],
    )
    .with_tikz(r"\mathord{\tikz{\draw (0,0) rectangle (1.1ex,0.7ex);}}"),
    Definition::new("smallcirc", 0, r"\circ", &[]),
    Definition::new("underdot", 1, r"\underset{\cdot}{#1}", &[]),
    Definition::new("underddot", 1, r"\underset{..}{#1}", &[]),
    Definition::new("underdddot", 1, r"\underset{...}{#1}", &[]),
    Definition::new("underddddot", 1, r"\underset{....}{#1}", &[]),
    Definition::new("underbreve", 1, r"\underset{\smile}{#1}", &[]),
    Definition::new("undercheck", 1, r"\underset{\check{}}{#1}", &[]),
    Definition::new("underhat", 1, r"\underset{\hat{}}{#1}", &[]),
    Definition::new("underring", 1, r"\underset{\circ}{#1}", &[]),
    Definition::new("underleftharpoon", 1, r"\underset{\leftharpoonup}{#1}", &[]),
    Definition::new("underrightharpoon", 1, r"\underset{\rightharpoonup}{#1}", &[]),
    Definition::new("enclose", 2, r"\boxed{#2}", &[])
        .with_tikz(ENCLOSE_TIKZ)
        .with_tikz_helper(ENCLOSE_MARK),
    // Greek letters with Latin-identical shapes.
    Definition::new("Alpha", 0, r"\mathrm{A}", &[]),
    Definition::new("Beta", 0, r"\mathrm{B}", &[]),
    Definition::new("Chi", 0, r"\mathrm{X}", &[]),
    Definition::new("Epsilon", 0, r"\mathrm{E}", &[]),
    Definition::new("Eta", 0, r"\mathrm{H}", &[]),
    Definition::new("Iota", 0, r"\mathrm{I}", &[]),
    Definition::new("Kappa", 0, r"\mathrm{K}", &[]),
    Definition::new("Mu", 0, r"\mathrm{M}", &[]),
    Definition::new("Nu", 0, r"\mathrm{N}", &[]),
    Definition::new("Omicron", 0, r"\mathrm{O}", &[]),
    Definition::new("Rho", 0, r"\mathrm{P}", &[]),
    Definition::new("Tau", 0, r"\mathrm{T}", &[]),
    Definition::new("Zeta", 0, r"\mathrm{Z}", &[]),
    Definition::new("omicron", 0, "o", &[]),
    // Symbols and accents supplied by alternate math fonts.
    Definition::new("dprime", 0, r"\mathord{\prime\mkern-2mu\prime}", &["unicode-math"]),
    Definition::new("trprime", 0, r"\mathord{\prime\mkern-2mu\prime\mkern-2mu\prime}", &["unicode-math"]),
    Definition::new("nsubset", 0, r"\not\subset", &["fdsymbol", "MnSymbol", "mathabx", "txfonts", "pxfonts", "newtxmath", "unicode-math"]),
    Definition::new("notni", 0, r"\not\ni", &["mathabx", "txfonts", "pxfonts", "newtxmath"]),
    Definition::new("overparen", 1, r"\overset{\frown}{#1}", &["unicode-math"]),
    Definition::new("underparen", 1, r"\underset{\smile}{#1}", &["unicode-math"]),
    Definition::new("overgroup", 1, r"\overbrace{#1}", &["fdsymbol", "MnSymbol", "mathabx", "newtxmath"]),
    Definition::new("undergroup", 1, r"\underbrace{#1}", &["fdsymbol", "MnSymbol", "mathabx", "newtxmath"]),
    Definition::new("overleftharpoon", 1, r"\overset{\leftharpoonup}{#1}", &["fdsymbol", "MnSymbol", "unicode-math"]),
    Definition::new("overrightharpoon", 1, r"\overset{\rightharpoonup}{#1}", &["fdsymbol", "MnSymbol", "unicode-math"]),
    Definition::new("neswarrow", 0, r"\mathrel{\ooalign{\hfil$\nearrow$\hfil\cr\hfil$\swarrow$\hfil\cr}}", &["fdsymbol", "MnSymbol", "unicode-math"]),
    Definition::new("nwsearrow", 0, r"\mathrel{\ooalign{\hfil$\nwarrow$\hfil\cr\hfil$\searrow$\hfil\cr}}", &["fdsymbol", "MnSymbol", "unicode-math"]),
    Definition::new("parallelogram", 0, r"\mathord{\square}", &["unicode-math"])
        .with_tikz(r"\mathord{\tikz{\draw (0,0) -- (1ex,0) -- (1.35ex,.7ex) -- (.35ex,.7ex) -- cycle;}}"),
    Definition::new("lambdabar", 0, r"\mathord{\lambda\mkern-7mu\raisebox{.9ex}{\rule{.65ex}{.04em}}\mkern2mu}", &["txfonts", "pxfonts", "newtxmath"]),
    Definition::new("oiiint", 0, contour_integral!(r"\iiint", r"\bigcirc"), &["fdsymbol", "txfonts", "pxfonts", "newtxmath", "unicode-math"]),
    Definition::new("Digamma", 0, r"\mathrm{F}", &["unicode-math"]),
    Definition::new("carriagereturn", 0, r"\hookleftarrow", &["unicode-math"])
        .with_tikz(r"\mathrel{\tikz{\draw[<-] (0,0) -- (1.2ex,0) -- (1.2ex,.8ex);}}"),
    // Optional package fallbacks.
    Definition::new("cancel", 1, overlaid_strike!("/"), &["cancel"])
        .with_tikz(marked_math!(r"\draw (eqntide@box.south west) -- (eqntide@box.north east);")),
    Definition::new("bcancel", 1, overlaid_strike!(r"\backslash"), &["cancel"])
        .with_tikz(marked_math!(r"\draw (eqntide@box.north west) -- (eqntide@box.south east);")),
    Definition::new("xcancel", 1, overlaid_strike!("/", r"\backslash"), &["cancel"])
        .with_tikz(marked_math!(r"\draw (eqntide@box.south west) -- (eqntide@box.north east) (eqntide@box.north west) -- (eqntide@box.south east);")),
    Definition::new("prescript", 3, r"{}_{#2}^{#1}#3", &["mathtools"]),
    Definition::new("overbracket", 1, r"\overbrace{#1}", &["mathtools"])
        .with_tikz(marked_math!(r"\draw (eqntide@box.north west) -- ++(0,1pt) -| (eqntide@box.north east);")),
    Definition::new("underbracket", 1, r"\underbrace{#1}", &["mathtools"])
        .with_tikz(marked_math!(r"\draw (eqntide@box.south west) -- ++(0,-1pt) -| (eqntide@box.south east);")),
    Definition::new("sfrac", 2, r"\ensuremath{\mathord{\raisebox{.35ex}{$\scriptstyle #1$}\!/\!\raisebox{-.2ex}{$\scriptstyle #2$}}}", &["xfrac"]),
    Definition::new("llbracket", 0, r"\mathopen{[\![}", &["stmaryrd", "txfonts", "pxfonts", "newtxmath"]),
    Definition::new("rrbracket", 0, r"\mathclose{]\!]}", &["stmaryrd", "txfonts", "pxfonts", "newtxmath"]),
    Definition::new("wideparen", 1, r"\overset{\frown}{#1}", &["yhmath", "fdsymbol", "MnSymbol", "mathabx"]),
    Definition::new("underaccent", 2, r"\underset{#1}{#2}", &["accents"]),
    Definition::new("undertilde", 1, r"\underset{\sim}{#1}", &["accents", "undertilde"]),
    Definition::new("iddots", 0, r"\mathinner{\mkern1mu\raise1pt\hbox{.}\mkern2mu\raise4pt\hbox{.}\mkern2mu\raise7pt\vbox{\kern7pt\hbox{.}}\mkern1mu}", &["mathdots"]),
    Definition::new("oiint", 0, contour_integral!(r"\iint", r"\bigcirc"), CONTOUR_PACKAGES),
    Definition::new("ointclockwise", 0, contour_integral!(r"\int", r"\circlearrowright"), CONTOUR_PACKAGES),
    Definition::new("ointctrclockwise", 0, contour_integral!(r"\int", r"\circlearrowleft"), CONTOUR_PACKAGES),
    Definition::new("varointclockwise", 0, contour_integral!(r"\oint", r"\circlearrowright"), CONTOUR_PACKAGES),
    Definition::new("mathscr", 1, r"\mathcal{#1}", &["mathrsfs", "euscript", "newtxmath", "unicode-math"]),
    Definition::new("degree", 0, r"^{\circ}", &["gensymb", "mathabx", "siunitx"]),
];

/// Return whether a bare LaTeX command name has a compatibility definition.
pub fn has_compat_definition(command_name: &str) -> bool {
    DEFINITIONS.iter().any(|entry| entry.name == command_name)
}

/// Add only the compatibility definitions needed by the document body.
pub(super) fn inject_compat_preamble(document: &str) -> String {
    let Some((offset, body)) = document_body(document) else {
        return document.to_owned();
    };

    let referenced: HashSet<_> = control_words(body).map(|word| word.name).collect();
    let mut candidates = DEFINITIONS
        .iter()
        .filter(|entry| referenced.contains(entry.name))
        .peekable();
    if candidates.peek().is_none() {
        return document.to_owned();
    }

    let preamble = &document[..offset];
    let defined: HashSet<_> = control_words(preamble)
        .chain(control_words(body))
        .filter_map(macro_target)
        .collect();
    let (packages, has_tikz) = preamble_packages(preamble);

    let mut definitions = String::new();
    for entry in candidates.filter(|entry| {
        !defined.contains(entry.name)
            && !entry
                .native_packages
                .iter()
                .any(|package| packages.contains(*package))
    }) {
        entry.write_to(&mut definitions, has_tikz);
    }

    if definitions.is_empty() {
        return document.to_owned();
    }

    let mut output = String::with_capacity(document.len() + HEADER.len() + definitions.len() + 1);
    output.push_str(preamble);
    if !preamble.is_empty() && !preamble.ends_with(['\r', '\n']) {
        output.push('\n');
    }
    output.push_str(HEADER);
    output.push_str(&definitions);
    output.push_str(&document[offset..]);
    output
}

struct Definition {
    name: &'static str,
    arguments: u8,
    body: &'static str,
    native_packages: &'static [&'static str],
    tikz_body: Option<&'static str>,
    tikz_helper: &'static str,
}

impl Definition {
    const fn new(
        name: &'static str,
        arguments: u8,
        body: &'static str,
        native_packages: &'static [&'static str],
    ) -> Self {
        Self {
            name,
            arguments,
            body,
            native_packages,
            tikz_body: None,
            tikz_helper: "",
        }
    }

    const fn with_tikz(mut self, body: &'static str) -> Self {
        self.tikz_body = Some(body);
        self
    }

    const fn with_tikz_helper(mut self, helper: &'static str) -> Self {
        self.tikz_helper = helper;
        self
    }

    fn write_to(&self, output: &mut String, has_tikz: bool) {
        let body = if has_tikz {
            output.push_str(self.tikz_helper);
            self.tikz_body.unwrap_or(self.body)
        } else {
            self.body
        };
        write!(output, r"\providecommand{{\{}}}", self.name).expect("writing to a string");
        if self.arguments > 0 {
            write!(output, "[{}]", self.arguments).expect("writing to a string");
        }
        writeln!(output, "{{{body}}}").expect("writing to a string");
    }
}

struct ControlWord<'a> {
    source: &'a str,
    name: &'a str,
    after: &'a str,
}

fn document_body(document: &str) -> Option<(usize, &str)> {
    for word in control_words(document).filter(|word| word.name == "begin") {
        if let Some((environment, body)) = read_group(word.after, '{', '}') {
            if environment == "document" {
                return Some((document.len() - word.source.len(), body));
            }
        }
    }
    None
}

fn preamble_packages(preamble: &str) -> (HashSet<String>, bool) {
    let mut packages = HashSet::new();
    let mut standalone_tikz = false;
    // A guarded package may be missing. Let TeX's \providecommand test the actual
    // definition in that case, including providers loaded indirectly by a style.
    let mut guarded_until = 0;
    for word in control_words(preamble) {
        let offset = preamble.len() - word.source.len();
        if word.name == "IfFileExists" {
            if let Some((_, after)) = read_group(word.after, '{', '}') {
                if let Some((_, tail)) = read_group(after, '{', '}') {
                    guarded_until = guarded_until.max(preamble.len() - tail.len());
                }
            }
        }
        if offset < guarded_until
            || !matches!(word.name, "usepackage" | "RequirePackage" | "documentclass")
        {
            continue;
        }
        let (options, after_options) =
            read_group(word.after, '[', ']').unwrap_or((Cow::Borrowed(""), word.after));
        let Some((argument, _)) = read_group(after_options, '{', '}') else {
            continue;
        };
        if word.name == "documentclass" {
            standalone_tikz |= argument.trim() == "standalone"
                && options.split(',').any(|option| {
                    let (key, value) = option.split_once('=').unwrap_or((option, "true"));
                    key.trim() == "tikz" && value.trim() == "true"
                });
        } else {
            packages.extend(argument.split(',').map(|package| package.trim().to_owned()));
        }
    }
    let has_tikz = standalone_tikz || TIKZ_PACKAGES.iter().any(|name| packages.contains(*name));
    (packages, has_tikz)
}

fn macro_target(word: ControlWord<'_>) -> Option<&str> {
    let after = skip_trivia(word.after);
    let target = match word.name {
        "newcommand"
        | "renewcommand"
        | "providecommand"
        | "NewDocumentCommand"
        | "RenewDocumentCommand"
        | "ProvideDocumentCommand"
        | "DeclareDocumentCommand"
        | "NewCommandCopy"
        | "RenewCommandCopy"
        | "ProvideCommandCopy"
        | "DeclareMathOperator"
        | "DeclareRobustCommand" => skip_trivia(after.strip_prefix('*').unwrap_or(after)),
        "def" | "edef" | "gdef" | "xdef" | "let" => after,
        _ => return None,
    };
    let name = if let Some(braced) = target.strip_prefix('{') {
        let (name, after) = read_control(skip_trivia(braced))?;
        if !skip_trivia(after).starts_with('}') {
            return None;
        }
        name
    } else {
        read_control(target)?.0
    };
    (!name.is_empty()).then_some(name)
}

fn control_words(mut source: &str) -> impl Iterator<Item = ControlWord<'_>> {
    std::iter::from_fn(move || loop {
        let start = &source[source.find(['\\', '%'])?..];
        if start.starts_with('%') {
            source = after_comment(start);
            continue;
        }
        let (name, after) = read_control(start)?;
        source = after;
        if name == "verb" {
            source = after_inline_verbatim(after);
        } else if !name.is_empty() {
            return Some(ControlWord {
                source: start,
                name,
                after,
            });
        }
    })
}

fn after_inline_verbatim(source: &str) -> &str {
    let literal = source.strip_prefix('*').unwrap_or(source);
    let line_end = literal.find(['\r', '\n', '\u{b}']).unwrap_or(literal.len());
    let mut chars = literal[..line_end].chars();
    if let Some(delimiter) = chars.next() {
        if let Some(end) = chars.as_str().find(delimiter) {
            return &literal[end + 2 * delimiter.len_utf8()..];
        }
    }
    &literal[line_end..]
}

// Consume either an ASCII control word or one escaped character.
fn read_control(source: &str) -> Option<(&str, &str)> {
    let control = source.strip_prefix('\\')?;
    let end = control
        .find(|ch: char| !ch.is_ascii_alphabetic())
        .unwrap_or(control.len());
    if end == 0 {
        let symbol_len = control.chars().next().map_or(0, char::len_utf8);
        return Some(("", &control[symbol_len..]));
    }
    Some(control.split_at(end))
}

fn read_group(source: &str, open: char, close: char) -> Option<(Cow<'_, str>, &str)> {
    let mut chunk = skip_trivia(source).strip_prefix(open)?;
    let original_len = chunk.len();
    let mut rest = chunk;
    let mut cleaned = String::new();
    let mut brace_depth = 0usize;
    loop {
        rest = &rest[rest.find(['\\', '%', '{', '}', close])?..];
        let prefix = || &chunk[..chunk.len() - rest.len()];
        match rest.as_bytes()[0] {
            b'\\' => rest = read_control(rest)?.1,
            b'%' => {
                cleaned.push_str(prefix());
                rest = after_comment(rest);
                chunk = rest;
            }
            delimiter if delimiter == close as u8 && brace_depth == 0 => {
                let argument = if chunk.len() == original_len {
                    Cow::Borrowed(prefix())
                } else {
                    cleaned.push_str(prefix());
                    Cow::Owned(cleaned)
                };
                return Some((argument, &rest[1..]));
            }
            b'{' => {
                brace_depth += 1;
                rest = &rest[1..];
            }
            delimiter => {
                if delimiter == b'}' {
                    brace_depth = brace_depth.saturating_sub(1);
                }
                rest = &rest[1..];
            }
        }
    }
}

fn skip_trivia(mut source: &str) -> &str {
    loop {
        source = source.trim_start_matches(|ch: char| ch.is_ascii_whitespace() || ch == '\u{b}');
        if !source.starts_with('%') {
            return source;
        }
        source = after_comment(source);
    }
}

fn after_comment(source: &str) -> &str {
    let Some(end) = source.find(['\r', '\n', '\u{b}']) else {
        return "";
    };
    let newline = &source[end..];
    newline.strip_prefix("\r\n").unwrap_or(&newline[1..])
}
