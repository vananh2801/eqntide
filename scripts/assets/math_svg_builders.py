"""STIX Two Math + Nunito Bold SVG builders for EqnTide Math-style icons.

Generates:
- 525 palette icons (40x26 viewBox) for every catalog entry in lookup.rs.
- 13 sidebar category icons (24x24 viewBox) for UI_GROUPS in palette.rs.

All font-derived glyphs are extracted to pure `<path>` elements via scoped
Fontconfig + Inkscape `--export-text-to-path`, combined with uniform rounded-rect
empty slots (`rx="1"`, `opacity="0.68"`, stroke `1.05`) and balanced optical
strokes (`1.5` / `1.25` / `1.05`).
"""

from __future__ import annotations

from dataclasses import dataclass

W = 40.0
H = 26.0
CX = 20.0
CY = 13.0

SIDEBAR_W = 24.0
SIDEBAR_H = 24.0
SIDEBAR_CX = 12.0
SIDEBAR_CY = 12.0

MATH_STROKE_MAIN = 1.5
MATH_STROKE_MID = 1.25
MATH_STROKE_FINE = 1.05
MATH_STROKE_OPTICAL = 0.35

# Compatibility aliases used by shared helpers in generate_palette_icons.py.
STROKE_MAIN = MATH_STROKE_MAIN
STROKE_MID = MATH_STROKE_MID
STROKE_FINE = MATH_STROKE_FINE

SLOT_STROKE = MATH_STROKE_FINE
SLOT_OPACITY = 0.68
SLOT_RX = 1.0
SLOT_SNAP_MAX = 1.0

SLOT_TIERS: tuple[tuple[float, float], ...] = (
    (4.0, 3.5),
    (4.2, 4.5),
    (6.0, 5.0),
    (6.5, 6.5),
    (6.5, 8.5),
    (8.5, 4.2),
    (8.5, 6.5),
    (9.5, 5.0),
    (10.0, 6.5),
    (12.0, 8.0),
    (9.0, 9.5),
    (11.5, 10.5),
    (15.0, 5.5),
)

SIDEBAR_ICONS: tuple[str, ...] = (
    "math-x-divide-y",
    "x-power-y",
    "parentheses",
    "math-integral",
    "sum",
    "matrix",
    "overline",
    "math-sin",
    "math-equal-lower",
    "arrows-left-right",
    "arrow-autofit-right",
    "math-avg",
    "alpha",
)


def snap_sw(sw: float) -> float:
    """Map a requested stroke width to the main, mid, or fine math stroke."""
    if sw >= 1.38:
        return MATH_STROKE_MAIN
    if sw >= 1.15:
        return MATH_STROKE_MID
    return MATH_STROKE_FINE


@dataclass(frozen=True)
class TextSpec:
    """Font text specification extracted to an SVG <path> via Inkscape."""

    key: str
    text: str
    family: str  # "STIX Two Math" or "Nunito"
    italic: bool = False
    bold: bool = False
    base_size: float = 18.0


@dataclass(frozen=True)
class TextPlacement:
    """Target placement box inside a canvas for an extracted font <path>."""

    key: str
    cx: float
    cy: float
    max_w: float
    max_h: float
    align: str = "center"  # "center" or "baseline"
    baseline_y: float = 17.5
    stretch_x: float = 1.0
    vinculum_to_x: float | None = None
    vinculum_sw: float = MATH_STROKE_MID
    optical_stroke: float = 0.0


FONT_SPECS: dict[str, TextSpec] = {}


def reg_text(
    key: str,
    text: str,
    family: str = "STIX Two Math",
    *,
    italic: bool = False,
    bold: bool = False,
    base_size: float = 18.0,
) -> str:
    FONT_SPECS[key] = TextSpec(
        key=key,
        text=text,
        family=family,
        italic=italic,
        bold=bold,
        base_size=base_size,
    )
    return key


# ---------------------------------------------------------------------------
# SVG Primitive Helpers
# ---------------------------------------------------------------------------

def fmt(v: float) -> str:
    s = f"{v:.3f}".rstrip("0").rstrip(".")
    return "0" if s == "-0" or s == "" else s


def svg_path(d: str, sw: float = MATH_STROKE_MAIN, opacity: float | None = None) -> str:
    sw = snap_sw(sw)
    op = f' opacity="{fmt(opacity)}"' if opacity is not None else ""
    sw_attr = "" if abs(sw - MATH_STROKE_MAIN) < 1e-3 else f' stroke-width="{fmt(sw)}"'
    return f'<path d="{d}"{sw_attr}{op} />'


def svg_filled_path(
    d: str,
    opacity: float | None = None,
    optical_stroke: float = 0.0,
) -> str:
    op = f' opacity="{fmt(opacity)}"' if opacity is not None else ""
    if optical_stroke > 0.0:
        return (
            f'<path d="{d}" fill="currentColor" stroke="currentColor" '
            f'stroke-width="{fmt(optical_stroke)}"{op} />'
        )
    return f'<path d="{d}" fill="currentColor" stroke="none"{op} />'


def svg_dot(x: float, y: float, r: float = 1.0) -> str:
    return f'<circle cx="{fmt(x)}" cy="{fmt(y)}" r="{fmt(r)}" fill="currentColor" stroke="none" />'


def snap_slot_size(w: float, h: float) -> tuple[float, float]:
    best = min(SLOT_TIERS, key=lambda tier: (tier[0] - w) ** 2 + (tier[1] - h) ** 2)
    if abs(best[0] - w) <= SLOT_SNAP_MAX and abs(best[1] - h) <= SLOT_SNAP_MAX:
        return best
    return w, h


def slot(x: float, y: float, w: float, h: float, *, snap: bool = True) -> str:
    if snap:
        nw, nh = snap_slot_size(w, h)
        x += (w - nw) / 2.0
        y += (h - nh) / 2.0
        w, h = nw, nh
    return (
        f'<rect x="{fmt(x)}" y="{fmt(y)}" width="{fmt(w)}" height="{fmt(h)}" '
        f'rx="{fmt(SLOT_RX)}" stroke-width="{fmt(SLOT_STROKE)}" opacity="{fmt(SLOT_OPACITY)}" />'
    )


def slot_c(cx: float, cy: float, w: float, h: float, *, snap: bool = True) -> str:
    return slot(cx - w / 2.0, cy - h / 2.0, w, h, snap=snap)


def wrap_svg(elements: list[str], width: float = W, height: float = H) -> str:
    body = "".join(elements)
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{int(width)}" height="{int(height)}" '
        f'viewBox="0 0 {int(width)} {int(height)}" fill="none" stroke="currentColor" '
        f'stroke-width="{fmt(MATH_STROKE_MAIN)}" stroke-linecap="round" stroke-linejoin="round">'
        f"{body}</svg>\n"
    )


def wrap_sidebar_svg(elements: list[str]) -> str:
    return wrap_svg(elements, width=SIDEBAR_W, height=SIDEBAR_H)


def stix_placement(
    key_suffix: str,
    glyph: str,
    cx: float,
    cy: float,
    max_w: float,
    max_h: float,
    *,
    base_size: float = 18.5,
    align: str = "center",
    baseline_y: float = 17.5,
    stretch_x: float = 1.0,
    vinculum_to_x: float | None = None,
    optical_stroke: float = 0.0,
) -> TextPlacement:
    key = reg_text(f"m-{key_suffix}", glyph, family="STIX Two Math", base_size=base_size)
    return TextPlacement(
        key=key,
        cx=cx,
        cy=cy,
        max_w=max_w,
        max_h=max_h,
        align=align,
        baseline_y=baseline_y,
        stretch_x=stretch_x,
        vinculum_to_x=vinculum_to_x,
        optical_stroke=optical_stroke,
    )


# ---------------------------------------------------------------------------
# Sidebar Math Icons (24x24)
# ---------------------------------------------------------------------------

def build_sidebar_icon(name: str) -> tuple[list[str], list[TextPlacement]]:
    if name == "math-x-divide-y":
        kx = reg_text("sb-x", "x", family="Nunito", bold=True, base_size=14.5)
        ky = reg_text("sb-y", "y", family="Nunito", bold=True, base_size=14.5)
        return (
            [svg_path("M3.5 12.0 H20.5", sw=MATH_STROKE_MAIN)],
            [
                TextPlacement(kx, SIDEBAR_CX, 5.5, 12.0, 9.0),
                TextPlacement(ky, SIDEBAR_CX, 18.2, 12.0, 10.5),
            ],
        )
    if name == "x-power-y":
        kx = reg_text("sb-xp-x", "x", family="Nunito", bold=True, base_size=18.0)
        ky = reg_text("sb-xp-y", "y", family="Nunito", bold=True, base_size=13.5)
        return (
            [],
            [
                TextPlacement(kx, 7.8, 15.4, 13.0, 14.0),
                TextPlacement(ky, 17.4, 6.8, 10.0, 11.0),
            ],
        )
    if name == "parentheses":
        return (
            [slot_c(SIDEBAR_CX, SIDEBAR_CY, 7.2, 9.6, snap=False)],
            [
                stix_placement("sb-lparen", "(", 4.4, SIDEBAR_CY, 6.5, 20.5, base_size=22.5),
                stix_placement("sb-rparen", ")", 19.6, SIDEBAR_CY, 6.5, 20.5, base_size=22.5),
            ],
        )
    if name == "math-integral":
        return [], [stix_placement("sb-int", "∫", SIDEBAR_CX, SIDEBAR_CY, 18.0, 21.5, base_size=23.5)]
    if name == "sum":
        return [], [stix_placement("sb-sum", "∑", SIDEBAR_CX, SIDEBAR_CY, 19.0, 20.0, base_size=21.5)]
    if name == "matrix":
        els = [
            slot_c(8.6, 8.4, 4.2, 4.2, snap=False),
            slot_c(15.4, 8.4, 4.2, 4.2, snap=False),
            slot_c(8.6, 15.6, 4.2, 4.2, snap=False),
            slot_c(15.4, 15.6, 4.2, 4.2, snap=False),
        ]
        return (
            els,
            [
                stix_placement("sb-lbrack", "[", 3.5, SIDEBAR_CY, 6.0, 20.5, base_size=22.5),
                stix_placement("sb-rbrack", "]", 20.5, SIDEBAR_CY, 6.0, 20.5, base_size=22.5),
            ],
        )
    if name == "overline":
        kx = reg_text("sb-ol-x", "x", family="Nunito", bold=True, base_size=18.5)
        return (
            [svg_path("M4.5 4.8 H19.5", sw=MATH_STROKE_MAIN)],
            [TextPlacement(kx, SIDEBAR_CX, 15.0, 14.0, 14.5)],
        )
    if name == "math-sin":
        ksin = reg_text("sb-sin", "sin", family="Nunito", bold=True, base_size=16.5)
        return [], [TextPlacement(ksin, SIDEBAR_CX, SIDEBAR_CY, 21.5, 15.0)]
    if name == "math-equal-lower":
        return [], [stix_placement("sb-leq", "≤", SIDEBAR_CX, SIDEBAR_CY, 19.5, 19.0, base_size=25.0)]
    if name == "arrows-left-right":
        return [], [
            stix_placement(
                "sb-lr",
                "\u21C4",
                SIDEBAR_CX,
                SIDEBAR_CY,
                17.0,
                15.4,
                base_size=19.8,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    if name == "arrow-autofit-right":
        return (
            [slot_c(SIDEBAR_CX, 6.8, 9.2, 6.4, snap=False)],
            [
                stix_placement(
                    "sb-larr-r",
                    "⟶",
                    SIDEBAR_CX,
                    17.0,
                    17.4,
                    8.9,
                    base_size=16.2,
                    optical_stroke=MATH_STROKE_OPTICAL,
                )
            ],
        )
    if name == "math-avg":
        return [], [stix_placement("sb-empty", "∅", SIDEBAR_CX, SIDEBAR_CY, 19.5, 19.5, base_size=26.0)]
    if name == "alpha":
        return [], [stix_placement("sb-alpha", "α", SIDEBAR_CX, SIDEBAR_CY, 19.0, 18.0, base_size=28.0)]
    raise ValueError(f"Unknown sidebar icon: {name}")


# ---------------------------------------------------------------------------
# Palette Math Builders (40x26)
# ---------------------------------------------------------------------------

FENCE_GLYPHS: dict[str, tuple[str, str]] = {
    "paren": ("(", ")"),
    "bracket": ("[", "]"),
    "brace": ("{", "}"),
    "angle": ("⟨", "⟩"),
    "bar": ("|", "|"),
    "norm": ("‖", "‖"),
    "floor": ("⌊", "⌋"),
    "ceiling": ("⌈", "⌉"),
    "double-bracket": ("⟦", "⟧"),
}

ARROW_GLYPHS: dict[str, str] = {
    "rightarrow": "→",
    "leftarrow": "←",
    "leftrightarrow": "↔",
    "Rightarrow": "⇒",
    "Leftarrow": "⇐",
    "Leftrightarrow": "⇔",
    "rightharpoonup": "⇀",
    "rightharpoondown": "⇁",
    "leftharpoonup": "↼",
    "leftharpoondown": "↽",
    "rightleftharpoons": "⇌",
    "leftrightharpoons": "⇋",
    "mapsto": "↦",
    "rightleftarrows": "⇄",
    "leftrightarrows": "⇆",
}

INTEGRAL_SPECS: dict[str, tuple[str, int]] = {
    "int": ("∫", 1),
    "iint": ("∬", 2),
    "iiint": ("∭", 3),
    "oint": ("∮", 1),
    "oiint": ("∯", 2),
    "oiiint": ("∰", 3),
    "varointclockwise": ("∲", 1),
    "ointctrclockwise": ("∳", 1),
}

BIG_OP_GLYPHS: dict[str, str] = {
    "sum": "∑",
    "prod": "∏",
    "coprod": "∐",
    "bigcap": "⋂",
    "bigcup": "⋃",
    "bigwedge": "⋀",
    "bigvee": "⋁",
    "bigotimes": "⨂",
    "bigoplus": "⨁",
    "bigodot": "⨀",
}


def fence_placement(kind: str, side: str, cx: float, cy: float = CY, *, base_size: float = 21.0, max_h: float = 20.0) -> TextPlacement:
    left_g, right_g = FENCE_GLYPHS[kind]
    glyph = left_g if side == "left" else right_g
    return stix_placement(f"fence-{kind}-{side}", glyph, cx, cy, 8.0, max_h, base_size=base_size)


def build_fractions(tid: str) -> tuple[list[str], list[TextPlacement]]:
    if tid == "frac":
        return [slot_c(CX, 6.2, 9.5, 6.8), svg_path("M9.5 13 H30.5", sw=MATH_STROKE_MAIN), slot_c(CX, 19.8, 9.5, 6.8)], []
    if tid == "tfrac":
        return [slot_c(CX, 7.2, 7.5, 5.5), svg_path("M12 13 H28", sw=MATH_STROKE_MID), slot_c(CX, 18.8, 7.5, 5.5)], []
    if tid == "dfrac":
        return [slot_c(CX, 5.8, 12.0, 7.6), svg_path("M7 13 H33", sw=MATH_STROKE_MAIN), slot_c(CX, 20.2, 12.0, 7.6)], []
    if tid == "sfrac":
        return (
            [slot_c(12.2, 7.4, 8.0, 6.2), slot_c(27.8, 18.6, 8.0, 6.2)],
            [stix_placement("frac-slash", "/", CX, CY, 10.0, 18.0, base_size=18.5)],
        )
    if tid == "binom":
        return (
            [slot_c(CX, 7.2, 9.0, 6.4), slot_c(CX, 18.8, 9.0, 6.4)],
            [fence_placement("paren", "left", 9.6, base_size=21.5), fence_placement("paren", "right", 30.4, base_size=21.5)],
        )
    if tid == "linear":
        return (
            [slot_c(11.0, CY, 9.0, 9.5), slot_c(29.0, CY, 9.0, 9.5)],
            [stix_placement("frac-slash", "/", CX, CY, 10.0, 17.5, base_size=18.0)],
        )
    if tid == "small-linear":
        return (
            [slot_c(13.2, 8.4, 6.4, 5.0), slot_c(26.8, 17.6, 6.4, 5.0)],
            [stix_placement("frac-slash-sm", "/", CX, CY, 9.0, 15.5, base_size=16.0)],
        )
    if tid == "sqrt":
        return (
            [slot_c(25.4, 15.0, 11.0, 10.2)],
            [stix_placement("sqrt-rad", "√", 11.6, 13.0, 16.0, 21.5, base_size=18.38, vinculum_to_x=34.5)],
        )
    if tid == "root":
        return (
            [slot_c(7.2, 6.4, 5.8, 5.2), slot_c(26.2, 15.0, 10.2, 10.2)],
            [stix_placement("root-rad", "√", 12.4, 13.2, 16.0, 21.0, base_size=18.38, vinculum_to_x=35.0)],
        )
    if tid == "long-division":
        return [svg_path("M10.5 21 C13 17.5 13 9.5 10.5 6.5 H31", sw=MATH_STROKE_MAIN), slot_c(21.5, 14.5, 11.5, 9.5)], []
    raise ValueError(tid)


def build_scripts(tid: str) -> tuple[list[str], list[TextPlacement]]:
    if tid == "sup":
        return [slot_c(16.0, 14.5, 10.5, 11.5), slot_c(26.8, 7.2, 6.5, 6.0)], []
    if tid == "sub":
        return [slot_c(16.0, 11.5, 10.5, 11.5), slot_c(26.8, 18.8, 6.5, 6.0)], []
    if tid == "subsup":
        return [slot_c(16.0, CY, 10.0, 11.0), slot_c(26.5, 6.8, 6.5, 5.8), slot_c(26.5, 19.2, 6.5, 5.8)], []
    if tid == "overset":
        return [slot_c(CX, 5.5, 9.0, 5.6), slot_c(CX, 16.5, 12.0, 10.0)], []
    if tid == "underset":
        return [slot_c(CX, 9.5, 12.0, 10.0), slot_c(CX, 20.5, 9.0, 5.6)], []
    if tid == "overunderset":
        return [slot_c(CX, 4.6, 8.5, 4.8), slot_c(CX, 13.0, 11.0, 6.8), slot_c(CX, 21.4, 8.5, 4.8)], []
    if tid.startswith("pre-"):
        _, pre, _, post = tid.split("-")
        els = [slot_c(CX, CY, 9.5, 10.5)]
        if pre in ("sup", "both"):
            els.append(slot_c(10.0, 6.8, 6.0, 5.6))
        if pre in ("sub", "both"):
            els.append(slot_c(10.0, 19.2, 6.0, 5.6))
        if post in ("sup", "both"):
            els.append(slot_c(30.0, 6.8, 6.0, 5.6))
        if post in ("sub", "both"):
            els.append(slot_c(30.0, 19.2, 6.0, 5.6))
        return els, []
    raise ValueError(tid)


def build_fences(tid: str) -> tuple[list[str], list[TextPlacement]]:
    simple_pairs = {
        "paren-both": ("paren", "paren"),
        "paren-left": ("paren", None),
        "paren-right": (None, "paren"),
        "bracket-both": ("bracket", "bracket"),
        "bracket-left": ("bracket", None),
        "bracket-right": (None, "bracket"),
        "brace-both": ("brace", "brace"),
        "brace-left": ("brace", None),
        "brace-right": (None, "brace"),
        "angle-both": ("angle", "angle"),
        "angle-left": ("angle", None),
        "angle-right": (None, "angle"),
        "bar-both": ("bar", "bar"),
        "bar-left": ("bar", None),
        "bar-right": (None, "bar"),
        "norm-both": ("norm", "norm"),
        "norm-left": ("norm", None),
        "norm-right": (None, "norm"),
        "floor-both": ("floor", "floor"),
        "floor-left": ("floor", None),
        "floor-right": (None, "floor"),
        "ceiling-both": ("ceiling", "ceiling"),
        "ceiling-left": ("ceiling", None),
        "ceiling-right": (None, "ceiling"),
        "bracket-paren": ("bracket", "paren"),
        "paren-bracket": ("paren", "bracket"),
        "ket": ("bar", "angle"),
        "bra": ("angle", "bar"),
        "double-bracket-both": ("double-bracket", "double-bracket"),
        "double-bracket-left": ("double-bracket", None),
        "double-bracket-right": (None, "double-bracket"),
    }
    if tid in simple_pairs:
        left_k, right_k = simple_pairs[tid]
        pls: list[TextPlacement] = []
        if left_k:
            lx = 9.5 if left_k != "double-bracket" else 8.8
            pls.append(fence_placement(left_k, "left", lx))
        if right_k:
            rx = 30.5 if right_k != "double-bracket" else 31.2
            pls.append(fence_placement(right_k, "right", rx))
        return [slot_c(CX, CY, 11.5, 11.5)], pls
    if tid == "bracket-left-left":
        return [slot_c(CX, CY, 11.5, 11.5)], [fence_placement("bracket", "left", 9.5), fence_placement("bracket", "left", 30.5)]
    if tid == "bracket-right-right":
        return [slot_c(CX, CY, 11.5, 11.5)], [fence_placement("bracket", "right", 9.5), fence_placement("bracket", "right", 30.5)]
    if tid == "bracket-open-open":
        return [slot_c(CX, CY, 11.5, 11.5)], [fence_placement("bracket", "right", 9.5), fence_placement("bracket", "left", 30.5)]
    if tid == "bra-ket":
        return (
            [slot_c(13.2, CY, 7.8, 10.5), slot_c(26.8, CY, 7.8, 10.5)],
            [
                fence_placement("angle", "left", 6.2),
                fence_placement("bar", "left", CX),
                fence_placement("angle", "right", 33.8),
            ],
        )
    if tid == "evaluation":
        return (
            [slot_c(14.0, CY, 11.0, 11.5), slot_c(29.5, 6.8, 6.0, 5.5), slot_c(29.5, 19.2, 6.0, 5.5)],
            [fence_placement("bar", "right", 23.0)],
        )
    if tid == "cases-two":
        els = [
            slot_c(17.5, 8.2, 7.5, 6.2),
            slot_c(28.0, 8.2, 7.5, 6.2),
            slot_c(17.5, 17.8, 7.5, 6.2),
            slot_c(28.0, 17.8, 7.5, 6.2),
        ]
        return els, [fence_placement("brace", "left", 8.8, base_size=22.5, max_h=21.0)]
    if tid == "cases-three":
        els: list[str] = []
        for ry in (5.8, 13.0, 20.2):
            els += [slot_c(17.5, ry, 7.2, 4.5), slot_c(28.0, ry, 7.2, 4.5)]
        return els, [fence_placement("brace", "left", 8.8, base_size=23.5, max_h=22.0)]
    if tid in ("system-brace-two", "system-bracket-two"):
        fk = "brace" if "brace" in tid else "bracket"
        els = [slot_c(22.5, 8.2, 15.0, 6.2), slot_c(22.5, 17.8, 15.0, 6.2)]
        return els, [fence_placement(fk, "left", 10.2, base_size=22.5, max_h=21.0)]
    if tid in ("system-brace-three", "system-bracket-three"):
        fk = "brace" if "brace" in tid else "bracket"
        els = [slot_c(22.5, ry, 15.0, 4.5) for ry in (5.8, 13.0, 20.2)]
        return els, [fence_placement(fk, "left", 10.2, base_size=23.5, max_h=22.0)]
    raise ValueError(tid)


def build_integrals_and_big_ops(group: str, tid: str) -> tuple[list[str], list[TextPlacement]]:
    if group == "Integrals" and tid in INTEGRAL_SPECS:
        glyph, _count = INTEGRAL_SPECS[tid]
        return [], [stix_placement(f"int-{tid}", glyph, CX, CY, 31.0, 21.0, base_size=21.5)]

    if tid in BIG_OP_GLYPHS:
        return [], [stix_placement(f"bigop-{tid}", BIG_OP_GLYPHS[tid], CX, CY, 22.0, 18.5, base_size=18.0)]

    parts = tid.split("-")
    if len(parts) == 3 and parts[1] in ("side", "stack") and parts[2] in ("lower", "both"):
        op_name, placement, bounds = parts
        is_int = op_name in INTEGRAL_SPECS
        if is_int:
            glyph, count = INTEGRAL_SPECS[op_name]
            if placement == "side":
                if count == 1:
                    op_x, max_w, max_h, base_sz = 10.8, 12.5, 16.5, 17.0
                    lim_x, lim_w, lim_h = 19.6, 5.6, 5.0
                    arg_x, arg_w = 30.0, 8.6
                elif count == 2:
                    op_x, max_w, max_h, base_sz = 10.4, 15.0, 15.5, 16.0
                    lim_x, lim_w, lim_h = 21.2, 5.4, 4.8
                    arg_x, arg_w = 30.8, 8.2
                else:
                    op_x, max_w, max_h, base_sz = 10.6, 17.0, 14.5, 14.8
                    lim_x, lim_w, lim_h = 22.4, 5.0, 4.6
                    arg_x, arg_w = 31.5, 7.6
                els = [slot_c(lim_x, 18.8, lim_w, lim_h)]
                if bounds == "both":
                    els.append(slot_c(lim_x, 7.2, lim_w, lim_h))
                els.append(slot_c(arg_x, CY, arg_w, 9.5))
                return els, [stix_placement(f"int-s-{op_name}", glyph, op_x, CY, max_w, max_h, base_size=base_sz)]
            op_x = 12.2
            op_cy = CY if bounds == "both" else 10.2
            max_h = 11.5 if bounds == "both" else 13.5
            base_sz = 12.2 if bounds == "both" else 14.2
            els = [slot_c(op_x, 21.8 if bounds == "both" else 20.5, 6.2, 4.4)]
            if bounds == "both":
                els.append(slot_c(op_x, 4.2, 6.2, 4.4))
            els.append(slot_c(28.5, CY, 10.0, 10.5))
            return els, [stix_placement(f"int-st-{op_name}-{bounds}", glyph, op_x, op_cy, 17.5, max_h, base_size=base_sz)]

        glyph = BIG_OP_GLYPHS[op_name]
        if placement == "side":
            els = [slot_c(20.6, 18.8, 5.6, 5.0)]
            if bounds == "both":
                els.append(slot_c(20.6, 7.2, 5.6, 5.0))
            els.append(slot_c(30.6, CY, 8.6, 9.5))
            return els, [stix_placement(f"bo-s-{op_name}", glyph, 11.2, CY, 14.5, 15.0, base_size=14.5)]
        op_x = 12.2
        op_cy = CY if bounds == "both" else 10.2
        max_h = 11.0 if bounds == "both" else 13.5
        base_sz = 11.2 if bounds == "both" else 13.5
        els = [slot_c(op_x, 21.8 if bounds == "both" else 20.5, 6.2, 4.4)]
        if bounds == "both":
            els.append(slot_c(op_x, 4.2, 6.2, 4.4))
        els.append(slot_c(28.5, CY, 10.0, 10.5))
        return els, [stix_placement(f"bo-st-{op_name}-{bounds}", glyph, op_x, op_cy, 15.0, max_h, base_size=base_sz)]
    raise ValueError((group, tid))


def build_matrices(tid: str) -> tuple[list[str], list[TextPlacement]]:
    def grid(rows: int, cols: int, fence: str | None = None) -> tuple[list[str], list[TextPlacement]]:
        els: list[str] = []
        cell_h = {1: 8.5, 2: 6.5, 3: 4.5, 4: 3.5}[rows]
        gap_y = {1: 0.0, 2: 4.0, 3: 3.2, 4: 2.5}[rows]
        cell_w = {1: 8.5, 2: 6.5, 3: 4.5, 4: 4.0}[cols]
        gap_x = {1: 0.0, 2: 4.5, 3: 3.5, 4: 3.2}[cols]
        if fence and cols == 3:
            cell_w, gap_x = 4.2, 2.8
        total_w = cols * cell_w + (cols - 1) * gap_x
        total_h = rows * cell_h + (rows - 1) * gap_y
        x0 = CX - total_w / 2.0
        y0 = CY - total_h / 2.0
        for row_idx in range(rows):
            for col_idx in range(cols):
                els.append(
                    slot(
                        x0 + col_idx * (cell_w + gap_x),
                        y0 + row_idx * (cell_h + gap_y),
                        cell_w,
                        cell_h,
                        snap=False,
                    )
                )
        pls: list[TextPlacement] = []
        if fence:
            pad_x = 4.4 if fence in ("paren", "norm") else 3.8
            base_sz = 21.5 if rows == 2 else 23.5
            max_h = 20.5 if rows == 2 else 22.5
            pls.append(fence_placement(fence, "left", x0 - pad_x, base_size=base_sz, max_h=max_h))
            pls.append(fence_placement(fence, "right", x0 + total_w + pad_x, base_size=base_sz, max_h=max_h))
        return els, pls

    plain_dims = {
        "plain-1x2": (1, 2),
        "plain-2x1": (2, 1),
        "plain-1x3": (1, 3),
        "plain-3x1": (3, 1),
        "plain-2x2": (2, 2),
        "plain-3x3": (3, 3),
        "plain-1x4": (1, 4),
        "plain-4x1": (4, 1),
        "plain-4x4": (4, 4),
    }
    if tid in plain_dims:
        return grid(*plain_dims[tid])
    fenced_map = {
        "pmatrix2": (2, 2, "paren"),
        "pmatrix3": (3, 3, "paren"),
        "bmatrix2": (2, 2, "bracket"),
        "bmatrix3": (3, 3, "bracket"),
        "vmatrix2": (2, 2, "bar"),
        "vmatrix3": (3, 3, "bar"),
        "Vmatrix2": (2, 2, "norm"),
        "Vmatrix3": (3, 3, "norm"),
    }
    if tid in fenced_map:
        return grid(*fenced_map[tid])
    if tid == "dots-row":
        return (
            [slot_c(9.0, CY, 6.5, 6.5), slot_c(31.0, CY, 6.5, 6.5)],
            [stix_placement("mat-cdots", "⋯", CX, CY, 9.0, 4.0, base_size=11.0)],
        )
    if tid == "dots-column":
        return (
            [slot_c(CX, 5.2, 6.5, 5.5), slot_c(CX, 20.8, 6.5, 5.5)],
            [stix_placement("mat-vdots", "⋮", CX, CY, 4.0, 7.6, base_size=11.0)],
        )
    if tid == "dots-matrix":
        els = [
            slot_c(10.0, 5.5, 5.0, 4.8, snap=False),
            slot_c(30.0, 5.5, 5.0, 4.8, snap=False),
            slot_c(10.0, 20.5, 5.0, 4.8, snap=False),
            slot_c(30.0, 20.5, 5.0, 4.8, snap=False),
        ]
        pls = [
            stix_placement("mat-cdots-top", "⋯", CX, 5.5, 9.0, 4.0, base_size=10.0),
            stix_placement("mat-cdots-bot", "⋯", CX, 20.5, 9.0, 4.0, base_size=10.0),
            stix_placement("mat-vdots-l", "⋮", 10.0, CY, 4.0, 7.0, base_size=9.5),
            stix_placement("mat-vdots-r", "⋮", 30.0, CY, 4.0, 7.0, base_size=9.5),
            stix_placement("mat-ddots", "⋱", CX, CY, 8.0, 7.0, base_size=10.5),
        ]
        return els, pls
    raise ValueError(tid)


def build_boxes(tid: str) -> tuple[list[str], list[TextPlacement]]:
    x0, y0, x1, y1 = 10.5, 4.5, 29.5, 21.5
    els = [slot_c(CX, CY, 11.5, 10.0)]
    if tid == "top-left":
        els.append(svg_path(f"M{fmt(x0)} {fmt(y1)} V{fmt(y0)} H{fmt(x1)}"))
    elif tid == "top-right":
        els.append(svg_path(f"M{fmt(x0)} {fmt(y0)} H{fmt(x1)} V{fmt(y1)}"))
    elif tid == "bottom-left":
        els.append(svg_path(f"M{fmt(x0)} {fmt(y0)} V{fmt(y1)} H{fmt(x1)}"))
    elif tid == "bottom-right":
        els.append(svg_path(f"M{fmt(x0)} {fmt(y1)} H{fmt(x1)} V{fmt(y0)}"))
    elif tid == "box":
        els.append(f'<rect x="{fmt(x0)}" y="{fmt(y0)}" width="{fmt(x1 - x0)}" height="{fmt(y1 - y0)}" />')
    elif tid == "roundedbox":
        els.append(f'<rect x="{fmt(x0)}" y="{fmt(y0)}" width="{fmt(x1 - x0)}" height="{fmt(y1 - y0)}" rx="3.5" />')
    elif tid == "top-bottom-left":
        els.append(svg_path(f"M{fmt(x1)} {fmt(y0)} H{fmt(x0)} V{fmt(y1)} H{fmt(x1)}"))
    elif tid == "top-bottom-right":
        els.append(svg_path(f"M{fmt(x0)} {fmt(y0)} H{fmt(x1)} V{fmt(y1)} H{fmt(x0)}"))
    elif tid == "top-left-right":
        els.append(svg_path(f"M{fmt(x0)} {fmt(y1)} V{fmt(y0)} H{fmt(x1)} V{fmt(y1)}"))
    elif tid == "bottom-left-right":
        els.append(svg_path(f"M{fmt(x0)} {fmt(y0)} V{fmt(y1)} H{fmt(x1)} V{fmt(y0)}"))
    else:
        raise ValueError(tid)
    return els, []


def build_embellishments(tid: str) -> tuple[list[str], list[TextPlacement]]:
    if tid in ("dot", "ddot", "dddot", "ddddot"):
        count = {"dot": 1, "ddot": 2, "dddot": 3, "ddddot": 4}[tid]
        els = [slot_c(CX, 15.2, 12.0, 10.5)]
        spacing = 3.2 if count <= 3 else 2.7
        for idx in range(count):
            els.append(svg_dot(CX + (idx - (count - 1) / 2.0) * spacing, 6.2, 1.05 if count <= 3 else 0.9))
        return els, []
    if tid in ("underdot", "underddot"):
        count = 1 if tid == "underdot" else 2
        els = [slot_c(CX, 10.8, 12.0, 10.5)]
        for idx in range(count):
            els.append(svg_dot(CX + (idx - (count - 1) / 2.0) * 3.4, 19.8, 1.05))
        return els, []
    if tid == "hat":
        return [slot_c(CX, 15.2, 12.0, 10.5)], [stix_placement("acc-hat", "\u02C6", CX, 6.2, 11.0, 5.5, base_size=24.0)]
    if tid == "check":
        return [slot_c(CX, 15.2, 12.0, 10.5)], [stix_placement("acc-check", "\u02C7", CX, 6.2, 11.0, 5.5, base_size=24.0)]
    if tid == "tilde":
        return [slot_c(CX, 15.2, 12.0, 10.5)], [stix_placement("acc-tilde", "\u02DC", CX, 6.2, 12.0, 5.0, base_size=25.0)]
    if tid == "undertilde":
        return [slot_c(CX, 10.8, 12.0, 10.5)], [stix_placement("acc-utilde", "\u02DC", CX, 19.8, 12.0, 5.0, base_size=25.0)]
    if tid == "breve":
        return [slot_c(CX, 15.2, 12.0, 10.5)], [stix_placement("acc-breve", "\u02D8", CX, 6.2, 11.0, 5.5, base_size=24.0)]
    if tid == "mathring":
        return [slot_c(CX, 15.5, 12.0, 10.2)], [stix_placement("acc-ring", "\u02DA", CX, 5.8, 8.0, 5.5, base_size=22.0)]
    if tid == "overleftharpoon":
        return [slot_c(CX, 15.2, 12.0, 10.5)], [
            stix_placement(
                "acc-olh",
                "↼",
                CX,
                6.2,
                13.8,
                4.9,
                base_size=14.6,
                stretch_x=1.25,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    if tid == "overrightharpoon":
        return [slot_c(CX, 15.2, 12.0, 10.5)], [
            stix_placement(
                "acc-orh",
                "⇀",
                CX,
                6.2,
                13.8,
                4.9,
                base_size=14.6,
                stretch_x=1.25,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    if tid == "underleftharpoon":
        return [slot_c(CX, 10.8, 12.0, 10.5)], [
            stix_placement(
                "acc-ulh",
                "↽",
                CX,
                19.8,
                13.8,
                4.9,
                base_size=14.6,
                stretch_x=1.25,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    if tid == "underrightharpoon":
        return [slot_c(CX, 10.8, 12.0, 10.5)], [
            stix_placement(
                "acc-urh",
                "⇁",
                CX,
                19.8,
                13.8,
                4.9,
                base_size=14.6,
                stretch_x=1.25,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    if tid == "cancel":
        return [slot_c(CX, CY, 12.5, 11.5), svg_path("M11.5 20.5 L28.5 5.5", sw=MATH_STROKE_MAIN)], []
    if tid == "bcancel":
        return [slot_c(CX, CY, 12.5, 11.5), svg_path("M11.5 5.5 L28.5 20.5", sw=MATH_STROKE_MAIN)], []
    if tid == "xcancel":
        return [slot_c(CX, CY, 12.5, 11.5), svg_path("M11.5 20.5 L28.5 5.5 M11.5 5.5 L28.5 20.5", sw=MATH_STROKE_MAIN)], []
    if tid == "strike-horizontal":
        return [slot_c(CX, CY, 12.5, 11.5), svg_path("M10.5 13 H29.5", sw=MATH_STROKE_MAIN)], []
    if tid in ("prime", "double-prime", "triple-prime"):
        glyph = {"prime": "′", "double-prime": "″", "triple-prime": "‴"}[tid]
        return [slot_c(16.0, 14.5, 10.5, 10.5)], [stix_placement(f"emb-{tid}", glyph, 26.2, 7.2, 9.5, 7.5, base_size=20.0)]
    if tid == "left-prime":
        return [slot_c(21.8, 14.5, 10.5, 10.5)], [stix_placement("emb-lprime", "′", 12.6, 7.2, 6.0, 7.5, base_size=20.0)]
    if tid == "back-prime":
        return [slot_c(16.5, 14.5, 10.5, 10.5)], [stix_placement("emb-bprime", "‵", 25.4, 7.2, 6.0, 7.5, base_size=20.0)]
    raise ValueError(tid)


def build_bars(tid: str) -> tuple[list[str], list[TextPlacement]]:
    if tid == "overline":
        return [svg_path("M11.5 6.0 H28.5", sw=MATH_STROKE_MAIN), slot_c(CX, 15.0, 12.5, 10.5)], []
    if tid == "underline":
        return [slot_c(CX, 11.0, 12.5, 10.5), svg_path("M11.5 20.0 H28.5", sw=MATH_STROKE_MAIN)], []
    if tid == "doubleoverline":
        return [svg_path("M11.5 4.4 H28.5 M11.5 7.4 H28.5", sw=MATH_STROKE_MID), slot_c(CX, 16.0, 12.5, 10.0)], []
    if tid == "doubleunderline":
        return [slot_c(CX, 10.0, 12.5, 10.0), svg_path("M11.5 18.6 H28.5 M11.5 21.6 H28.5", sw=MATH_STROKE_MID)], []
    if tid == "widehat":
        return [slot_c(CX, 15.5, 12.5, 10.2)], [
            stix_placement("bar-what", "\u02C6", CX, 6.2, 16.5, 5.5, base_size=24.0, stretch_x=2.1)
        ]
    if tid == "widetilde":
        return [slot_c(CX, 15.5, 12.5, 10.2)], [
            stix_placement("bar-wtilde", "\u02DC", CX, 6.2, 17.0, 5.0, base_size=24.0, stretch_x=2.0)
        ]
    if tid == "wideparen":
        return [slot_c(CX, 15.5, 12.5, 10.2)], [stix_placement("bar-wparen", "\u23DC", CX, 6.2, 17.5, 6.0, base_size=24.0)]
    if tid == "underparen":
        return [slot_c(CX, 10.5, 12.5, 10.2)], [stix_placement("bar-uparen", "\u23DD", CX, 19.8, 17.5, 6.0, base_size=24.0)]
    if tid in ("overleftarrow", "overrightarrow", "overleftrightarrow"):
        glyph = {"overleftarrow": "\u27F5", "overrightarrow": "\u27F6", "overleftrightarrow": "\u27F7"}[tid]
        return [slot_c(CX, 15.2, 12.5, 10.2)], [
            stix_placement(
                f"bar-{tid}",
                glyph,
                CX,
                6.0,
                16.2,
                5.7,
                base_size=12.15,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    if tid in ("underleftarrow", "underrightarrow", "underleftrightarrow"):
        glyph = {"underleftarrow": "\u27F5", "underrightarrow": "\u27F6", "underleftrightarrow": "\u27F7"}[tid]
        return [slot_c(CX, 10.8, 12.5, 10.2)], [
            stix_placement(
                f"bar-{tid}",
                glyph,
                CX,
                20.0,
                16.2,
                5.7,
                base_size=12.15,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    if tid in ("overbrace", "overbrace-label"):
        labeled = tid.endswith("-label")
        els = [slot_c(CX, 18.2 if labeled else 15.8, 12.5, 8.2 if labeled else 10.0)]
        if labeled:
            els.append(slot_c(CX, 3.6, 8.5, 4.0))
        return els, [stix_placement(f"bar-{tid}", "\u23DE", CX, 10.2 if labeled else 6.6, 18.0, 5.5, base_size=24.0)]
    if tid in ("underbrace", "underbrace-label"):
        labeled = tid.endswith("-label")
        els = [slot_c(CX, 7.8 if labeled else 10.2, 12.5, 8.2 if labeled else 10.0)]
        if labeled:
            els.append(slot_c(CX, 22.4, 8.5, 4.0))
        return els, [stix_placement(f"bar-{tid}", "\u23DF", CX, 15.8 if labeled else 19.4, 18.0, 5.5, base_size=24.0)]
    if tid in ("overbracket", "overbracket-label"):
        labeled = tid.endswith("-label")
        els = [slot_c(CX, 18.2 if labeled else 15.5, 12.5, 8.4 if labeled else 10.2)]
        if labeled:
            els.append(slot_c(CX, 3.8, 8.5, 4.0))
        return els, [stix_placement(f"bar-{tid}", "\u23B4", CX, 10.0 if labeled else 6.4, 18.0, 5.0, base_size=24.0)]
    if tid in ("underbracket", "underbracket-label"):
        labeled = tid.endswith("-label")
        els = [slot_c(CX, 7.8 if labeled else 10.5, 12.5, 8.4 if labeled else 10.2)]
        if labeled:
            els.append(slot_c(CX, 22.2, 8.5, 4.0))
        return els, [stix_placement(f"bar-{tid}", "\u23B5", CX, 16.0 if labeled else 19.6, 18.0, 5.0, base_size=24.0)]
    if tid == "overline-label":
        return [slot_c(CX, 5.0, 9.0, 4.8), svg_path("M11 10.2 H29", sw=MATH_STROKE_MAIN), slot_c(CX, 17.5, 12.0, 9.0)], []
    if tid == "underline-label":
        return [slot_c(CX, 8.5, 12.0, 9.0), svg_path("M11 15.8 H29", sw=MATH_STROKE_MAIN), slot_c(CX, 21.0, 9.0, 4.8)], []
    if tid == "doubleoverline-label":
        return [slot_c(CX, 4.2, 8.5, 4.2), svg_path("M11 8.6 H29 M11 11.4 H29", sw=MATH_STROKE_MID), slot_c(CX, 18.2, 12.0, 8.2)], []
    if tid == "doubleunderline-label":
        return [slot_c(CX, 7.8, 12.0, 8.2), svg_path("M11 14.6 H29 M11 17.4 H29", sw=MATH_STROKE_MID), slot_c(CX, 21.8, 8.5, 4.2)], []
    raise ValueError(tid)


def build_arrows(tid: str, glyph: str | None) -> tuple[list[str], list[TextPlacement]]:
    assert glyph is not None, f"Missing arrow glyph for {tid}"
    if tid.lower().startswith("long"):
        return [], [
            stix_placement(
                f"arr-{tid}",
                glyph,
                CX,
                CY,
                27.5,
                15.8,
                base_size=19.0,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    horizontal_short = {
        "rightarrow",
        "leftarrow",
        "leftrightarrow",
        "Rightarrow",
        "Leftarrow",
        "Leftrightarrow",
        "rightharpoonup",
        "rightharpoondown",
        "leftharpoonup",
        "leftharpoondown",
        "rightleftharpoons",
        "leftrightharpoons",
        "mapsto",
        "rightleftarrows",
        "leftrightarrows",
        "hookrightarrow",
        "hookleftarrow",
    }
    if tid in horizontal_short:
        return [], [
            stix_placement(
                f"arr-{tid}",
                glyph,
                CX,
                CY,
                21.5,
                15.8,
                base_size=19.0,
                stretch_x=1.18,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    return [], [
        stix_placement(
            f"arr-{tid}",
            glyph,
            CX,
            CY,
            21.0,
            16.2,
            base_size=18.6,
            optical_stroke=MATH_STROKE_OPTICAL,
        )
    ]


def build_labeled_arrows(tid: str) -> tuple[list[str], list[TextPlacement]]:
    base, pos = tid.rsplit("-", 1)
    long_arrow_glyphs = {
        "rightarrow": "\u27F6",
        "leftarrow": "\u27F5",
        "leftrightarrow": "\u27F7",
        "Rightarrow": "\u27F9",
        "Leftarrow": "\u27F8",
        "Leftrightarrow": "\u27FA",
        "mapsto": "\u27FC",
    }
    if pos == "top":
        els = [slot_c(CX, 6.8, 10.0, 6.2)]
        arrow_cy = 17.5
        max_w = 22.7
    elif pos == "bottom":
        els = [slot_c(CX, 19.2, 10.0, 6.2)]
        arrow_cy = 8.5
        max_w = 22.7
    elif pos == "both":
        els = [slot_c(CX, 4.1, 9.5, 4.6), slot_c(CX, 21.9, 9.5, 4.6)]
        arrow_cy = CY
        max_w = 22.3
    else:
        raise ValueError(tid)

    if base in long_arrow_glyphs:
        max_h = 8.9 if pos == "both" else 9.7
        base_size = 15.8 if pos == "both" else 17.0
        return els, [
            stix_placement(
                f"larr-{base}-{pos}",
                long_arrow_glyphs[base],
                CX,
                arrow_cy,
                max_w,
                max_h,
                base_size=base_size,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    if base in ("rightharpoonup", "leftharpoonup"):
        max_h = 6.5 if pos == "both" else 7.3
        base_size = 17.0 if pos == "both" else 18.2
        return els, [
            stix_placement(
                f"larr-{base}-{pos}",
                ARROW_GLYPHS[base],
                CX,
                arrow_cy,
                max_w,
                max_h,
                base_size=base_size,
                stretch_x=1.42,
                optical_stroke=MATH_STROKE_OPTICAL,
            )
        ]
    if base == "rightleftarrows":
        dy = 1.7 if pos == "both" else 1.9
        return els, [
            stix_placement(
                f"larr-{base}-{pos}-top",
                "\u27F6",
                CX,
                arrow_cy - dy,
                22.3,
                5.85,
                base_size=15.8,
                optical_stroke=MATH_STROKE_OPTICAL,
            ),
            stix_placement(
                f"larr-{base}-{pos}-bot",
                "\u27F5",
                CX,
                arrow_cy + dy,
                22.3,
                5.85,
                base_size=15.8,
                optical_stroke=MATH_STROKE_OPTICAL,
            ),
        ]
    if base in ("rightleftharpoons", "leftrightharpoons"):
        top_glyph, bot_glyph = (
            ("⇀", "↽") if base == "rightleftharpoons" else ("↼", "⇁")
        )
        center_y = {"top": 17.6, "bottom": 8.4, "both": CY}[pos]
        dy = 3.0 if pos == "both" else 3.15
        return els, [
            stix_placement(
                f"larr-{base}-{pos}-top",
                top_glyph,
                CX,
                center_y - dy,
                22.3,
                4.9,
                base_size=15.8,
                stretch_x=1.55,
                optical_stroke=MATH_STROKE_OPTICAL,
            ),
            stix_placement(
                f"larr-{base}-{pos}-bot",
                bot_glyph,
                CX,
                center_y + dy,
                22.3,
                4.9,
                base_size=15.8,
                stretch_x=1.55,
                optical_stroke=MATH_STROKE_OPTICAL,
            ),
        ]
    raise ValueError(f"Unsupported labeled arrow base: {base}")


def build_spaces(tid: str, glyph: str | None) -> tuple[list[str], list[TextPlacement]]:
    if tid == "ldots":
        assert glyph is not None
        return [], [stix_placement("sp-ldots", glyph, CX, CY, 19.0, 6.0, base_size=18.5, align="baseline", baseline_y=17.5)]
    if tid in ("cdots", "vdots", "ddots", "iddots"):
        assert glyph is not None
        return [], [stix_placement(f"sp-{tid}", glyph, CX, CY, 19.0, 16.5, base_size=18.5)]
    widths = {
        "space-0.083333": 4.0,
        "space-0.166667": 6.5,
        "space-0.222222": 9.5,
        "space-0.277778": 13.0,
        "space-1": 18.0,
        "space-2": 26.0,
    }
    if tid in widths:
        half = widths[tid] / 2.0
        els = [
            svg_path(f"M{fmt(CX - half)} 6.5 V19.5", sw=MATH_STROKE_MAIN),
            svg_path(f"M{fmt(CX + half)} 6.5 V19.5", sw=MATH_STROKE_MAIN),
        ]
        if widths[tid] >= 9.0:
            els.append(
                svg_path(
                    f"M{fmt(CX - half + 2.2)} 19.5 H{fmt(CX + half - 2.2)}",
                    sw=MATH_STROKE_FINE,
                    opacity=SLOT_OPACITY,
                )
            )
        return els, []
    raise ValueError(tid)


def build_functions(tid: str) -> tuple[list[str], list[TextPlacement]]:
    if tid == "lim":
        key = reg_text("mfn-lim", "lim", family="Nunito", bold=True, base_size=11.0)
        els = [slot_c(12.2, 18.4, 5.8, 4.8), slot_c(27.8, 18.4, 5.8, 4.8)]
        pls = [
            TextPlacement(key, CX, 6.8, 24.0, 10.5, align="baseline", baseline_y=11.0),
            stix_placement("mfn-lim-arr", "→", CX, 18.4, 5.8, 5.5, base_size=9.5),
        ]
        return els, pls
    if tid in ("min", "max"):
        key = reg_text(f"mfn-{tid}", tid, family="Nunito", bold=True, base_size=11.0)
        return [slot_c(CX, 18.4, 7.0, 4.8)], [TextPlacement(key, CX, 6.8, 26.0, 10.5, align="baseline", baseline_y=11.0)]
    key = reg_text(f"mfn-{tid}", tid, family="Nunito", bold=True, base_size=12.5)
    return [], [TextPlacement(key, CX, CY, 34.5, 16.5, align="baseline", baseline_y=16.5)]


def build_greek(group: str, tid: str, glyph: str) -> tuple[list[str], list[TextPlacement]]:
    key = reg_text(f"mg-{group}-{tid}", glyph, family="STIX Two Math", base_size=20.0)
    return [], [TextPlacement(key, CX, CY, 20.0, 18.5)]


def build_symbols(tid: str, glyph: str | None) -> tuple[list[str], list[TextPlacement]]:
    special_chars = {
        "number-set-R": "\u211D",
        "number-set-Z": "\u2124",
        "number-set-C": "\u2102",
        "number-set-Q": "\u211A",
        "number-set-N": "\u2115",
        "script-A": "\U0001D49C",
        "script-B": "\u212C",
        "script-S": "\U0001D4AE",
        "script-R": "\u211B",
        "script-N": "\U0001D4A9",
        "fraktur-A": "\U0001D504",
        "fraktur-B": "\U0001D505",
        "fraktur-S": "\U0001D516",
        "fraktur-R": "\u211C",
        "fraktur-N": "\U0001D511",
    }
    if tid in special_chars:
        return [], [stix_placement(f"sym-{tid}", special_chars[tid], CX, CY, 22.0, 19.0, base_size=21.0)]
    if tid == "imath":
        return [], [stix_placement("sym-imath", "\U0001D6A4", CX, CY, 18.0, 18.0, base_size=21.0)]
    if tid == "jmath":
        return [], [stix_placement("sym-jmath", "\U0001D6A5", CX, CY, 18.0, 18.0, base_size=21.0)]
    assert glyph is not None, f"Unhandled symbol: {tid}"
    return [], [stix_placement(f"sym-{tid}", glyph, CX, CY, 24.0, 19.5, base_size=21.0)]


def build_entry(group: str, tid: str, glyph: str | None) -> tuple[list[str], list[TextPlacement]]:
    if group == "Fractions":
        return build_fractions(tid)
    if group == "Scripts":
        return build_scripts(tid)
    if group == "Fences":
        return build_fences(tid)
    if group in ("Integrals", "Sums", "BigOperators"):
        return build_integrals_and_big_ops(group, tid)
    if group == "Matrices":
        return build_matrices(tid)
    if group == "Boxes":
        return build_boxes(tid)
    if group == "Embellishments":
        return build_embellishments(tid)
    if group == "Bars":
        return build_bars(tid)
    if group == "Arrows":
        return build_arrows(tid, glyph)
    if group == "LabeledArrows":
        return build_labeled_arrows(tid)
    if group in ("Operators", "Relations", "Sets", "Logic"):
        assert glyph is not None, f"Missing glyph for {group}/{tid}"
        return [], [stix_placement(f"{group}-{tid}", glyph, CX, CY, 26.0, 19.5, base_size=21.5)]
    if group == "Spaces":
        return build_spaces(tid, glyph)
    if group == "Functions":
        return build_functions(tid)
    if group in ("GreekLower", "GreekUpper"):
        assert glyph is not None
        return build_greek(group, tid, glyph)
    if group == "Symbols":
        return build_symbols(tid, glyph)
    raise ValueError(f"Unknown catalog group: {group}")
