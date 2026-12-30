//! Offline TikZ and PGFplots library completions.

use super::{PackageBundle, TikzCompletionItem};

const LIB_POSITIONING: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!("base left", "Place relative to left baseline"),
        key!("base right", "Place relative to right baseline"),
        key!("mid left", "Place relative to left midline"),
        key!("mid right", "Place relative to right midline"),
        plain!("on grid", "Measure node distance between centers"),
    ],
};

const LIB_ANGLES: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!("angle radius", "Radius of the angle arc pic"),
        key!("angle eccentricity", "Radial factor for the angle label"),
        plain!("right angle", "Draw a right-angle square pic"),
        key!("pic text", "Text label attached to a pic"),
        key!("pic text options", "Style keys for a pic text label"),
    ],
};

const LIB_QUOTES: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!("every edge quotes/.style", "Style all quoted edge labels"),
        key!("every label quotes/.style", "Style all quoted node labels"),
        plain!("quotes mean label", "Interpret node quotes as labels"),
        plain!("quotes mean pin", "Interpret node quotes as pins"),
        plain!("auto", "Automatically position edge labels"),
        plain!("swap", "Flip label to the opposite side"),
    ],
};

const LIB_CALC: PackageBundle = PackageBundle {
    commands: &[framed!(
        r"\pgfextra",
        "Execute TeX code inside a TikZ path",
        "{}"
    )],
    environments: &[],
    option_keys: &[],
};

const LIB_DECORATIONS_MORPHING: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("decorate", "Apply the active path decoration"),
        key!("decoration", "Choose and configure path decoration"),
        key!("amplitude", "Amplitude of wave or zigzag decoration"),
        key!("segment length", "Length of one decoration cycle"),
        key!("pre length", "Undecorated lead-in segment length"),
        key!("post length", "Undecorated tail segment length"),
        key!("aspect", "Coil loop aspect ratio"),
        plain!("random steps", "Randomly perturbed path decoration"),
        plain!("snake", "Wavy snake decoration"),
        plain!("zigzag", "Sawtooth zigzag decoration"),
        plain!("coil", "Spring coil decoration"),
        plain!("bumps", "Semicircular bumps decoration"),
        plain!("saw", "Asymmetric saw decoration"),
    ],
};

const LIB_DECORATIONS_MARKINGS: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("decorate", "Apply markings along the path"),
        key!("decoration", "Configure decoration markings"),
        key!("mark", "Place a marking at a path position"),
        key!("postaction", "Run an extra path action after drawing"),
        key!("preaction", "Run an extra path action before drawing"),
    ],
};

const LIB_DECORATIONS_REPLACING: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("decorate", "Apply a path-replacing decoration"),
        key!("decoration", "Configure brace or replacement decoration"),
        key!("amplitude", "Height of curly brace decoration"),
        key!("raise", "Offset decoration perpendicular to path"),
        plain!("mirror", "Flip decoration across path"),
        key!("aspect", "Position of brace tip along path"),
    ],
};

const LIB_PATTERNS: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!("pattern", "Fill path with a hatch or dot pattern"),
        key!("pattern color", "Color for pattern strokes"),
        key!("preaction", "Fill background before pattern"),
        key!("postaction", "Overlay pattern after fill"),
    ],
};

const LIB_SHADINGS: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!("shading", "Select gradient shading style"),
        key!("shading angle", "Rotate linear shading angle"),
        key!("top color", "Top color for vertical gradient"),
        key!("bottom color", "Bottom color for vertical gradient"),
        key!("left color", "Left color for horizontal gradient"),
        key!("right color", "Right color for horizontal gradient"),
        key!("inner color", "Center color for radial gradient"),
        key!("outer color", "Edge color for radial gradient"),
        key!("ball color", "Base color for 3D ball shading"),
    ],
};

const LIB_INTERSECTIONS: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!("name path", "Assign a path name for intersections"),
        key!("name path global", "Assign a global path name"),
        key!(
            "name intersections",
            "Compute named intersection coordinates"
        ),
    ],
};

const LIB_FIT: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[key!("fit", "Size node to enclose listed coordinates")],
};

const LIB_BACKGROUNDS: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("on background layer", "Draw scope on the background layer"),
        plain!(
            "show background rectangle",
            "Draw rectangle behind the picture"
        ),
        key!(
            "background rectangle/.style",
            "Style the background rectangle"
        ),
        plain!("framed", "Draw a frame around the picture"),
        plain!(
            "tight background",
            "Remove padding from background rectangle"
        ),
        plain!("gridded", "Draw a grid behind the picture"),
    ],
};

const LIB_SHAPES_GEOMETRIC: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("regular polygon", "Regular polygon node shape"),
        key!(
            "regular polygon sides",
            "Number of sides for regular polygon"
        ),
        plain!("star", "Star polygon node shape"),
        key!("star points", "Number of points on a star node"),
        key!("star point ratio", "Outer-to-inner radius ratio of a star"),
        plain!("trapezium", "Trapezium node shape"),
        plain!("semicircle", "Semicircle node shape"),
        plain!("cylinder", "Cylinder node shape"),
        plain!("kite", "Kite node shape"),
        plain!("dart", "Dart node shape"),
        plain!("isosceles triangle", "Isosceles triangle node shape"),
        plain!("circular sector", "Circular sector node shape"),
        key!("shape aspect", "Aspect ratio of geometric node shape"),
        key!("shape border rotate", "Rotate geometric shape border"),
    ],
};

const LIB_SHAPES_ARROWS: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("single arrow", "Block single-arrow node shape"),
        plain!("double arrow", "Block double-arrow node shape"),
        plain!("arrow box", "Box with protruding arrows"),
        key!(
            "single arrow head extend",
            "Width of single arrow head flange"
        ),
    ],
};

const LIB_SHAPES_MULTIPART: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("rectangle split", "Multi-part rectangular node"),
        key!(
            "rectangle split parts",
            "Number of parts in split rectangle"
        ),
        plain!(
            "rectangle split horizontal",
            "Arrange split rectangle parts horizontally"
        ),
        plain!("circle split", "Two-part circular node"),
    ],
};

const LIB_MATRIX: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!(
            "matrix of nodes",
            "Automatically wrap matrix cells in nodes"
        ),
        plain!(
            "matrix of math nodes",
            "Wrap matrix cells in math-mode nodes"
        ),
        plain!(
            "nodes in empty cells",
            "Create nodes even for empty matrix cells"
        ),
        key!("left delimiter", "Scalable delimiter left of matrix"),
        key!("right delimiter", "Scalable delimiter right of matrix"),
        key!("above delimiter", "Scalable delimiter above matrix"),
        key!("below delimiter", "Scalable delimiter below matrix"),
    ],
};

const LIB_TREES: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!("grow", "Tree growth direction"),
        key!("grow'", "Counter-clockwise tree growth direction"),
        key!("level distance", "Distance between tree levels"),
        key!("sibling distance", "Distance between tree siblings"),
        key!(
            "edge from parent/.style",
            "Style edges from parent to child"
        ),
        key!("level 1/.style", "Style level 1 tree nodes"),
        key!("level 2/.style", "Style level 2 tree nodes"),
        plain!("missing", "Reserve space for an omitted tree child"),
    ],
};

const LIB_AUTOMATA: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("state", "Automaton state node"),
        plain!("initial", "Mark state as initial"),
        key!("initial text", "Label on initial-state arrow"),
        key!("initial where", "Direction of initial-state arrow"),
        plain!("accepting", "Mark state with double accepting circle"),
        plain!("loop", "Self-loop edge on a state"),
        plain!("loop above", "Self-loop above a state"),
        plain!("loop below", "Self-loop below a state"),
        plain!("loop left", "Self-loop left of a state"),
        plain!("loop right", "Self-loop right of a state"),
    ],
};

const LIB_MINDMAP: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("mindmap", "Enable mindmap diagram styling"),
        plain!("concept", "Mindmap concept node"),
        key!("concept color", "Color of a mindmap concept"),
        plain!("root concept", "Root mindmap concept node"),
        plain!("level 1 concept", "First-level mindmap concept"),
        plain!("level 2 concept", "Second-level mindmap concept"),
        plain!("annotation", "Mindmap annotation node"),
        plain!("grow cyclic", "Arrange child concepts radially"),
    ],
};

const LIB_GRAPHS: PackageBundle = PackageBundle {
    commands: &[plain!(r"\graph", "Draw a graph using TikZ graphs syntax")],
    environments: &[],
    option_keys: &[
        key!("grow right sep", "Horizontal spacing between graph nodes"),
        key!("grow down sep", "Vertical spacing between graph nodes"),
        key!("branch down", "Vertical spacing between graph branches"),
        key!("branch right", "Horizontal spacing between graph branches"),
        plain!(
            "use existing nodes",
            "Reuse previously declared nodes in graph"
        ),
        plain!("fresh nodes", "Always create new nodes in graph"),
        plain!("simple", "Allow at most one edge between node pairs"),
        plain!("multi", "Allow parallel edges between node pairs"),
    ],
};

const LIB_3D: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!(
            "canvas is xy plane at z",
            "Project 2D coordinates onto an xy plane"
        ),
        key!(
            "canvas is xz plane at y",
            "Project 2D coordinates onto an xz plane"
        ),
        key!(
            "canvas is yz plane at x",
            "Project 2D coordinates onto an yz plane"
        ),
        key!("plane origin", "Origin for a custom 3D canvas plane"),
        key!("plane x", "Local x-axis for a 3D canvas plane"),
        key!("plane y", "Local y-axis for a 3D canvas plane"),
    ],
};

const LIB_SHADOWS: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("drop shadow", "Draw a shifted drop shadow"),
        plain!("copy shadow", "Draw an outline copy shadow"),
        plain!("circular drop shadow", "Draw a circular drop shadow"),
        plain!("general shadow", "Draw a customizable shadow"),
        plain!("blur shadow", "Draw a soft blurred shadow"),
        key!("shadow xshift", "Horizontal offset of shadow"),
        key!("shadow yshift", "Vertical offset of shadow"),
        key!("shadow opacity", "Opacity of shadow fill"),
        key!("shadow blur radius", "Blur radius for blur shadow"),
    ],
};

const PGFPLOTS_LIB_GROUPPLOTS: PackageBundle = PackageBundle {
    commands: &[plain!(
        r"\nextgroupplot",
        "Advance to the next groupplot cell"
    )],
    environments: &[plain!("groupplot", "Grid of aligned PGFplots axes")],
    option_keys: &[
        key!("group style", "Configure groupplot layout and spacing"),
        key!("group size", "Columns by rows of groupplot cells"),
        key!("horizontal sep", "Horizontal gap between groupplot cells"),
        key!("vertical sep", "Vertical gap between groupplot cells"),
        key!("xlabels at", "Choose which groupplot rows show x-labels"),
        key!("ylabels at", "Choose which groupplot columns show y-labels"),
    ],
};

const PGFPLOTS_LIB_FILLBETWEEN: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!("name path", "Name a plot path for fill between"),
        plain!("fill between", "Fill area between two named paths"),
        key!("soft clip", "Clip filled region to a domain"),
        plain!(
            "split",
            "Style segments above and below crossings separately"
        ),
    ],
};

const PGFPLOTS_LIB_POLAR: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[plain!("polaraxis", "PGFplots polar coordinate axes")],
    option_keys: &[],
};

const PGFPLOTS_LIB_STATISTICS: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("boxplot", "Draw a statistical box plot"),
        key!(
            "boxplot prepared",
            "Draw a box plot from precomputed quartiles"
        ),
        key!("hist", "Compute and draw a histogram"),
    ],
};

const PGFPLOTS_LIB_DATEPLOT: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!(
            "date coordinates in",
            "Parse ISO date coordinates on an axis"
        ),
        key!("date ZERO", "Reference zero date for dateplot"),
    ],
};

const PGFPLOTS_LIB_UNITS: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        plain!("use units", "Append physical units to axis labels"),
        key!("x unit", "Unit for x-axis label"),
        key!("y unit", "Unit for y-axis label"),
        key!("z unit", "Unit for z-axis label"),
    ],
};

const PGFPLOTS_LIB_COLORMAPS: PackageBundle = PackageBundle {
    commands: &[],
    environments: &[],
    option_keys: &[
        key!("colormap name", "Select a named PGFplots colormap"),
        plain!("colormap/viridis", "Perceptually uniform viridis colormap"),
        plain!("colormap/hot", "Hot black-red-yellow colormap"),
        plain!("colormap/cool", "Cool cyan-magenta colormap"),
        plain!("colormap/bluered", "Diverging blue-red colormap"),
        plain!("colormap/jet", "Rainbow jet colormap"),
    ],
};

/// Returns the curated bundle for a `\usetikzlibrary` name, if available.
pub(in crate::app::tikz::vocab) fn tikz_library_bundle(name: &str) -> Option<PackageBundle> {
    match name {
        "positioning" => Some(LIB_POSITIONING),
        "angles" => Some(LIB_ANGLES),
        "quotes" => Some(LIB_QUOTES),
        "calc" => Some(LIB_CALC),
        "decorations.pathmorphing" => Some(LIB_DECORATIONS_MORPHING),
        "decorations.markings" => Some(LIB_DECORATIONS_MARKINGS),
        "decorations.pathreplacing" => Some(LIB_DECORATIONS_REPLACING),
        "patterns" | "patterns.meta" => Some(LIB_PATTERNS),
        "shadings" => Some(LIB_SHADINGS),
        "intersections" => Some(LIB_INTERSECTIONS),
        "fit" => Some(LIB_FIT),
        "backgrounds" => Some(LIB_BACKGROUNDS),
        "shapes.geometric" => Some(LIB_SHAPES_GEOMETRIC),
        "shapes.arrows" => Some(LIB_SHAPES_ARROWS),
        "shapes.multipart" => Some(LIB_SHAPES_MULTIPART),
        "matrix" => Some(LIB_MATRIX),
        "trees" => Some(LIB_TREES),
        "automata" => Some(LIB_AUTOMATA),
        "mindmap" => Some(LIB_MINDMAP),
        "graphs" => Some(LIB_GRAPHS),
        "3d" => Some(LIB_3D),
        "shadows" | "shadows.blur" => Some(LIB_SHADOWS),
        _ => None,
    }
}

/// Returns the curated bundle for a `\usepgfplotslibrary` name, if available.
pub(in crate::app::tikz::vocab) fn pgfplots_library_bundle(name: &str) -> Option<PackageBundle> {
    match name {
        "groupplots" => Some(PGFPLOTS_LIB_GROUPPLOTS),
        "fillbetween" => Some(PGFPLOTS_LIB_FILLBETWEEN),
        "polar" => Some(PGFPLOTS_LIB_POLAR),
        "statistics" => Some(PGFPLOTS_LIB_STATISTICS),
        "dateplot" => Some(PGFPLOTS_LIB_DATEPLOT),
        "units" => Some(PGFPLOTS_LIB_UNITS),
        "colormaps" => Some(PGFPLOTS_LIB_COLORMAPS),
        _ => None,
    }
}
