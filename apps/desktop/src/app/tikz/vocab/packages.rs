//! Curated offline completion sets activated by `\usepackage` and `\usetikzlibrary`.

use super::super::catalog::TikzCompletionItem;

macro_rules! plain {
    ($name:literal, $_detail:literal $(,)?) => {
        TikzCompletionItem::static_plain($name)
    };
}

macro_rules! framed {
    ($name:literal, $_detail:literal, $suffix:literal $(,)?) => {
        TikzCompletionItem::static_framed($name, concat!($name, $suffix), $suffix)
    };
}

macro_rules! key {
    ($name:literal, $_detail:literal $(,)?) => {
        TikzCompletionItem::static_key($name, concat!($name, "="))
    };
}

mod libraries;

pub(super) use libraries::{pgfplots_library_bundle, tikz_library_bundle};

const PGFPLOTS_PACKAGE: PackageBundle = PackageBundle {
    commands: &[
        plain!(r"\addplot3", "Add a 3D PGFplots data series"),
        framed!(r"\legend", "Set PGFplots legend entries", "{}"),
        framed!(r"\pgfplotstableread", "Load a PGFplots data table", "{}{}"),
        plain!(r"\nextgroupplot", "Advance to the next groupplot cell"),
        framed!(
            r"\pgfplotsextra",
            "Defer TikZ drawing until axis limits are set",
            "{}"
        ),
    ],
    environments: &[
        plain!("polaraxis", "PGFplots polar coordinate axes"),
        plain!("ternaryaxis", "PGFplots ternary coordinate axes"),
    ],
    option_keys: &[
        key!("compat", "Set PGFplots compatibility version"),
        key!("width", "Set axis width"),
        key!("height", "Set axis height"),
        key!("title", "Set axis title"),
        key!("xlabel", "Set x-axis label"),
        key!("ylabel", "Set y-axis label"),
        key!("zlabel", "Set z-axis label"),
        key!("xmin", "Set lower x-axis limit"),
        key!("xmax", "Set upper x-axis limit"),
        key!("ymin", "Set lower y-axis limit"),
        key!("ymax", "Set upper y-axis limit"),
        key!("zmin", "Set lower z-axis limit"),
        key!("zmax", "Set upper z-axis limit"),
        key!("grid", "Enable axis grid lines"),
        key!("major grid style", "Style major grid lines"),
        key!("minor grid style", "Style minor grid lines"),
        key!("axis lines", "Choose axis box or centered axes"),
        key!("axis x line", "Place the horizontal axis line"),
        key!("axis y line", "Place the vertical axis line"),
        key!("xtick", "Set x-axis tick positions"),
        key!("ytick", "Set y-axis tick positions"),
        key!("xticklabels", "Set x-axis tick labels"),
        key!("yticklabels", "Set y-axis tick labels"),
        key!("domain", "Set plot evaluation domain"),
        key!("y domain", "Set 3D plot y-evaluation domain"),
        key!("samples", "Set number of plot samples"),
        key!("samples y", "Set number of 3D plot y-samples"),
        key!(
            "restrict y to domain",
            "Discard plot points outside y-domain"
        ),
        key!("unbounded coords", "Handle NaN or infinite plot values"),
        key!("legend pos", "Place the axis legend"),
        key!("legend style", "Customize the legend box"),
        key!("legend entries", "List legend labels"),
        key!("enlargelimits", "Pad axis limits around plotted data"),
        key!("mark", "Choose plot point marker"),
        key!("mark size", "Set plot marker radius"),
        plain!("only marks", "Plot markers without connecting lines"),
        plain!("no markers", "Plot lines without point markers"),
        plain!("const plot", "Draw a piecewise constant step plot"),
        plain!("ybar", "Draw vertical bar chart"),
        plain!("xbar", "Draw horizontal bar chart"),
        plain!("surf", "Draw a shaded 3D surface"),
        plain!("mesh", "Draw a wireframe 3D mesh"),
        key!("shader", "Choose surface shading model"),
        key!("view", "Set 3D camera azimuth and elevation"),
        key!("colormap name", "Select PGFplots colormap"),
    ],
};

const CIRCUITIKZ_PACKAGE: PackageBundle = PackageBundle {
    commands: &[framed!(
        r"\ctikzset",
        "Configure CircuiTikZ style keys",
        "{}"
    )],
    environments: &[plain!("circuitikz", "Electrical circuit diagram")],
    option_keys: &[
        plain!("american", "Use American circuit symbols"),
        plain!("european", "Use European circuit symbols"),
        plain!("american voltages", "Use American voltage markings"),
        plain!("european voltages", "Use European voltage markings"),
        plain!("american currents", "Use American current arrows"),
        plain!("european currents", "Use European current arrows"),
        key!("bipoles/length", "Set base length for circuit bipoles"),
        plain!("R", "Resistor bipole"),
        plain!("vR", "Variable resistor bipole"),
        plain!("C", "Capacitor bipole"),
        plain!("L", "Inductor bipole"),
        plain!("D", "Diode bipole"),
        plain!("led", "Light-emitting diode"),
        plain!("V", "Voltage source"),
        plain!("I", "Current source"),
        plain!("sV", "Sinusoidal voltage source"),
        plain!("sI", "Sinusoidal current source"),
        plain!("battery", "Battery source"),
        plain!("battery1", "Single-cell battery"),
        plain!("battery2", "Two-cell battery"),
        plain!("ground", "Ground reference node"),
        plain!("tlground", "Tailless ground node"),
        plain!("short", "Wire segment"),
        plain!("open", "Open circuit gap"),
        plain!("o-o", "Open terminal dots at both ends"),
        plain!("*-*", "Filled junction dots at both ends"),
        plain!("*-o", "Junction dot to open terminal"),
        plain!("o-*", "Open terminal to junction dot"),
        key!("l", "Component label"),
        key!("l_", "Component label below path"),
        key!("l^", "Component label above path"),
        key!("v", "Voltage drop label"),
        key!("v_", "Voltage drop label below path"),
        key!("v^", "Voltage drop label above path"),
        key!("i", "Current label"),
        key!("i_", "Current label below path"),
        key!("i^", "Current label above path"),
        key!("f", "Current flow arrow label"),
        key!("a", "Annotation label"),
        plain!("invert", "Flip bipole polarity"),
        plain!("mirror", "Mirror bipole across path"),
        plain!("nmos", "N-channel MOSFET node"),
        plain!("pmos", "P-channel MOSFET node"),
        plain!("npn", "NPN bipolar transistor node"),
        plain!("pnp", "PNP bipolar transistor node"),
        plain!("op amp", "Operational amplifier node"),
        plain!("and port", "Logical AND gate"),
        plain!("or port", "Logical OR gate"),
        plain!("not port", "Logical NOT gate"),
        plain!("xor port", "Logical XOR gate"),
        plain!("nand port", "Logical NAND gate"),
        plain!("nor port", "Logical NOR gate"),
        plain!("switch", "Generic switch"),
        plain!("closing switch", "Normally-open closing switch"),
        plain!("opening switch", "Normally-closed opening switch"),
        plain!("ammeter", "Ammeter instrument"),
        plain!("voltmeter", "Voltmeter instrument"),
        plain!("lamp", "Lamp bipole"),
    ],
};

const TKZ_EUCLIDE_PACKAGE: PackageBundle = PackageBundle {
    commands: &[
        plain!(r"\tkzDefPoint", "Define a geometric point"),
        plain!(r"\tkzDefPoints", "Define multiple geometric points"),
        plain!(r"\tkzDefMidPoint", "Define the midpoint of a segment"),
        plain!(r"\tkzDefPointBy", "Define a point by geometric transform"),
        plain!(r"\tkzDefTriangleCenter", "Define a triangle center"),
        plain!(
            r"\tkzDefCircle",
            "Define a circle from geometric constraints"
        ),
        plain!(r"\tkzDefLine", "Define a line such as mediator or bisector"),
        plain!(r"\tkzInterLL", "Intersect two lines"),
        plain!(r"\tkzInterLC", "Intersect a line and a circle"),
        plain!(r"\tkzInterCC", "Intersect two circles"),
        framed!(r"\tkzGetPoint", "Store the constructed point", "{}"),
        framed!(r"\tkzGetPoints", "Store two constructed points", "{}{}"),
        framed!(r"\tkzGetLength", "Store a measured length", "{}"),
        plain!(r"\tkzDrawPoint", "Draw one geometric point"),
        plain!(r"\tkzDrawPoints", "Draw multiple geometric points"),
        plain!(r"\tkzDrawSegment", "Draw a line segment"),
        plain!(r"\tkzDrawSegments", "Draw multiple line segments"),
        plain!(r"\tkzDrawLine", "Draw an extended line"),
        plain!(r"\tkzDrawLines", "Draw multiple extended lines"),
        plain!(r"\tkzDrawPolygon", "Draw a polygon"),
        plain!(r"\tkzDrawCircle", "Draw a circle"),
        plain!(r"\tkzDrawArc", "Draw a circular arc"),
        plain!(r"\tkzFillPolygon", "Fill a polygon"),
        plain!(r"\tkzFillCircle", "Fill a circle"),
        plain!(r"\tkzMarkAngle", "Mark an angle arc"),
        plain!(r"\tkzMarkRightAngle", "Mark a right angle"),
        plain!(r"\tkzMarkSegment", "Add tick marks to a segment"),
        plain!(r"\tkzMarkSegments", "Add tick marks to multiple segments"),
        plain!(r"\tkzLabelPoint", "Label a geometric point"),
        plain!(r"\tkzLabelPoints", "Label multiple geometric points"),
        plain!(r"\tkzLabelSegment", "Label a line segment"),
        plain!(r"\tkzLabelAngle", "Label an angle"),
        plain!(r"\tkzInit", "Initialize the Euclidean bounding box"),
        plain!(r"\tkzClip", "Clip drawing to the initialized box"),
        plain!(r"\tkzGrid", "Draw a coordinate grid"),
        plain!(r"\tkzAxeXY", "Draw labeled Cartesian axes"),
        plain!(r"\tkzSetUpPoint", "Configure default point style"),
        plain!(r"\tkzSetUpLine", "Configure default line style"),
        plain!(r"\tkzSetUpStyle", "Define a reusable tkz-euclide style"),
    ],
    environments: &[],
    option_keys: &[
        key!("size", "Set marker or symbol size"),
        key!("mark", "Set point or segment mark"),
        key!("add", "Extend a line past its defining points"),
        plain!("swap", "Flip label to the opposite side"),
    ],
};

const TKZ_TAB_PACKAGE: PackageBundle = PackageBundle {
    commands: &[
        framed!(
            r"\tkzTabInit",
            "Initialize a sign or variation table",
            "{}{}"
        ),
        framed!(r"\tkzTabLine", "Add a sign row to a tkz-tab table", "{}"),
        framed!(
            r"\tkzTabVar",
            "Add a variation row to a tkz-tab table",
            "{}"
        ),
        framed!(
            r"\tkzTabIma",
            "Place an image value on a variation arrow",
            "{}{}{}{}",
        ),
        framed!(
            r"\tkzTabVal",
            "Place an intermediate value in a variation table",
            "{}{}{}{}{}",
        ),
        framed!(r"\tkzTabSlope", "Annotate slope on a variation arrow", "{}"),
        framed!(r"\tkzTabSetup", "Configure global tkz-tab options", "{}"),
    ],
    environments: &[],
    option_keys: &[
        key!("lgt", "Width of the first column in tkz-tab"),
        key!("espcl", "Column width in tkz-tab"),
        key!("deltacl", "Margin around boundary entries in tkz-tab"),
        plain!("nocadre", "Omit outer frame of tkz-tab table"),
        plain!("color", "Enable cell coloring in tkz-tab"),
        key!("colorT", "Background color for header row"),
        key!("colorC", "Background color for first column"),
        key!("colorL", "Background color for sign rows"),
        key!("colorV", "Background color for variation rows"),
    ],
};

const TIKZ_CD_PACKAGE: PackageBundle = PackageBundle {
    commands: &[
        plain!(r"\arrow", "Draw a commutative diagram arrow"),
        plain!(r"\ar", "Shorthand for a commutative diagram arrow"),
        framed!(r"\tikzcdset", "Configure tikz-cd diagram options", "{}"),
    ],
    environments: &[plain!("tikzcd", "Commutative diagram")],
    option_keys: &[
        key!("sep", "Set both row and column separation"),
        plain!("cramped", "Use tighter spacing for inline diagrams"),
        key!("ampersand replacement", "Substitute column separator macro"),
        key!("arrow style", "Choose arrow tip style family"),
        plain!("hookrightarrow", "Hooked right arrow"),
        plain!("hookleftarrow", "Hooked left arrow"),
        plain!("twoheadrightarrow", "Epimorphism double-head arrow"),
        plain!("rightarrowtail", "Monomorphism tailed arrow"),
        plain!("Rightarrow", "Double right arrow"),
        plain!("Leftarrow", "Double left arrow"),
        plain!("Leftrightarrow", "Double bidirectional arrow"),
        plain!("mapsto", "Maps-to arrow"),
        plain!("equal", "Equality double line"),
        plain!("phantom", "Invisible positioning arrow"),
        plain!("swap", "Place arrow label on opposite side"),
        plain!("description", "Break arrow line around its label"),
        plain!("marking", "Place symbol directly on the arrow"),
        key!("from", "Explicit source cell for an arrow"),
        key!("to", "Explicit target cell for an arrow"),
        key!("shift left", "Shift arrow left of its baseline"),
        key!("shift right", "Shift arrow right of its baseline"),
        plain!("crossing over", "Clear background behind crossing arrow"),
    ],
};

const CHEMFIG_PACKAGE: PackageBundle = PackageBundle {
    commands: &[
        framed!(r"\chemfig", "Draw a chemical structure", "{}"),
        framed!(
            r"\setchemfig",
            "Configure chemfig bond and atom options",
            "{}"
        ),
        plain!(r"\schemestart", "Begin a chemical reaction scheme"),
        plain!(r"\schemestop", "End a chemical reaction scheme"),
        plain!(r"\arrow", "Draw a reaction scheme arrow"),
        framed!(r"\chemname", "Place a name below a molecule", "{}{}"),
        framed!(
            r"\charge",
            "Attach charges or lone pairs to an atom",
            "{}{}"
        ),
        framed!(
            r"\definesubmol",
            "Define a reusable submolecule macro",
            "{}{}"
        ),
    ],
    environments: &[],
    option_keys: &[
        key!("atom sep", "Distance between bonded atoms"),
        key!("bond offset", "Gap between atom label and bond"),
        key!("double bond sep", "Spacing between double bond lines"),
        key!("angle increment", "Base angular step for bonds"),
        key!("bond style", "TikZ style applied to chemical bonds"),
        key!("node style", "TikZ style applied to atom nodes"),
        key!("arrow offset", "Padding before and after scheme arrows"),
        key!("arrow coeff", "Scale factor for scheme arrow length"),
        key!("arrow style", "TikZ style applied to scheme arrows"),
    ],
};

const XCOLOR_PACKAGE: PackageBundle = PackageBundle {
    commands: &[
        framed!(r"\definecolor", "Define a named color", "{}{}{}"),
        framed!(r"\colorlet", "Define a color expression alias", "{}{}"),
        framed!(r"\color", "Switch current text color", "{}"),
        framed!(r"\textcolor", "Color a span of text", "{}{}"),
        framed!(r"\colorbox", "Draw text on a colored background", "{}{}"),
        framed!(
            r"\fcolorbox",
            "Draw framed text on a colored background",
            "{}{}{}"
        ),
    ],
    environments: &[],
    option_keys: &[],
};

const MATH_PACKAGES: PackageBundle = PackageBundle {
    commands: &[
        framed!(r"\xrightarrow", "Extensible right arrow", "{}"),
        framed!(r"\xleftarrow", "Extensible left arrow", "{}"),
        framed!(r"\mathfrak", "Fraktur math letters", "{}"),
        framed!(r"\mathscr", "Script math letters", "{}"),
        framed!(r"\boldsymbol", "Bold math symbol", "{}"),
        framed!(r"\boxed", "Frame a math expression", "{}"),
        framed!(r"\substack", "Multi-line subscript", "{}"),
        framed!(r"\cfrac", "Continued fraction", "{}{}"),
        framed!(r"\dbinom", "Display binomial", "{}{}"),
        framed!(r"\tbinom", "Text binomial", "{}{}"),
        plain!(r"\implies", "Implies arrow"),
        plain!(r"\iff", "If and only if arrow"),
        plain!(r"\therefore", "Therefore symbol"),
        plain!(r"\because", "Because symbol"),
        plain!(r"\coloneqq", "Definition equals"),
        plain!(r"\eqqcolon", "Reverse definition equals"),
    ],
    environments: &[
        plain!("gather*", "Unnumbered centered equations"),
        plain!("multline", "Numbered multi-line equation"),
        plain!("multline*", "Unnumbered multi-line equation"),
        plain!("dcases", "Display-style piecewise cases"),
        plain!("smallmatrix", "Compact inline matrix"),
    ],
    option_keys: &[],
};

const SIUNITX_PACKAGE: PackageBundle = PackageBundle {
    commands: &[
        framed!(r"\qty", "Format a physical quantity with unit", "{}{}"),
        framed!(r"\num", "Format a number", "{}"),
        framed!(r"\unit", "Format a physical unit", "{}"),
        framed!(r"\ang", "Format an angle", "{}"),
        framed!(r"\qtyrange", "Format a range of quantities", "{}{}{}"),
        framed!(r"\numrange", "Format a range of numbers", "{}{}"),
        framed!(r"\sisetup", "Configure siunitx formatting options", "{}"),
    ],
    environments: &[],
    option_keys: &[],
};

const PHYSICS_PACKAGE: PackageBundle = PackageBundle {
    commands: &[
        framed!(r"\dv", "Ordinary derivative", "{}{}"),
        framed!(r"\pdv", "Partial derivative", "{}{}"),
        plain!(r"\grad", "Gradient operator"),
        plain!(r"\div", "Divergence operator"),
        plain!(r"\curl", "Curl operator"),
        framed!(r"\bra", "Dirac bra vector", "{}"),
        framed!(r"\ket", "Dirac ket vector", "{}"),
        framed!(r"\braket", "Dirac inner product", "{}{}"),
        framed!(r"\abs", "Absolute value", "{}"),
        framed!(r"\norm", "Vector norm", "{}"),
        framed!(r"\eval", "Evaluation bar", "{}"),
    ],
    environments: &[],
    option_keys: &[],
};

const FOREST_PACKAGE: PackageBundle = PackageBundle {
    commands: &[framed!(r"\forestset", "Configure Forest tree styles", "{}")],
    environments: &[plain!("forest", "Linguistic or syntax tree")],
    option_keys: &[
        key!("for tree", "Apply style keys to every tree node"),
        key!("s sep", "Sibling separation in Forest trees"),
        key!("l sep", "Level separation in Forest trees"),
        key!("grow", "Tree growth direction"),
        key!("parent anchor", "Anchor where edges leave parent"),
        key!("child anchor", "Anchor where edges meet child"),
        key!("calign", "Child alignment strategy"),
        key!("tier", "Align nodes horizontally by tier"),
        key!("edge", "Style for edges to parent"),
    ],
};

/// Bundled completion entries associated with one TeX package or TikZ/PGFplots library.
#[derive(Clone, Copy)]
pub(super) struct PackageBundle {
    /// Commands introduced by the package or library.
    pub(super) commands: &'static [TikzCompletionItem],
    /// Environments introduced by the package or library.
    pub(super) environments: &'static [TikzCompletionItem],
    /// TikZ/PGF option keys introduced by the package or library.
    pub(super) option_keys: &'static [TikzCompletionItem],
}

/// Returns the curated bundle for a `\usepackage` / `\RequirePackage` name, if available.
pub(super) fn package_bundle(name: &str) -> Option<PackageBundle> {
    match name {
        "pgfplots" => Some(PGFPLOTS_PACKAGE),
        "circuitikz" => Some(CIRCUITIKZ_PACKAGE),
        "tkz-euclide" => Some(TKZ_EUCLIDE_PACKAGE),
        "tkz-tab" => Some(TKZ_TAB_PACKAGE),
        "tikz-cd" => Some(TIKZ_CD_PACKAGE),
        "chemfig" => Some(CHEMFIG_PACKAGE),
        "xcolor" | "color" => Some(XCOLOR_PACKAGE),
        "amsmath" | "amssymb" | "mathtools" => Some(MATH_PACKAGES),
        "siunitx" => Some(SIUNITX_PACKAGE),
        "physics" => Some(PHYSICS_PACKAGE),
        "forest" => Some(FOREST_PACKAGE),
        _ => None,
    }
}
