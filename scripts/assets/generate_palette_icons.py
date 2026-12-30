#!/usr/bin/env python3
"""Generate Tabler-style 40x26 SVGs and deterministic desktop source mappings.

Usage:
  python3 scripts/assets/generate_palette_icons.py          # Generate SVGs + source mappings
  python3 scripts/assets/generate_palette_icons.py --check  # Verify catalog sync, SVGs, source mappings, and hashes
"""

from __future__ import annotations

import argparse
from collections import defaultdict
from dataclasses import dataclass
import hashlib
import html
import json
import math
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
import palette_svg_builders as builders  # noqa: E402
import math_svg_builders as math_builders  # noqa: E402

ROOT = SCRIPT_DIR.parent.parent
CATALOG_PATH = ROOT / "crates/eqntide/src/catalog/lookup.rs"
PALETTE_RS_PATH = ROOT / "apps/desktop/src/palette.rs"
FONT_DIR = ROOT / "assets/fonts"
SVG_OUT_DIR = ROOT / "assets/icons/sources/palette"
SOURCE_MANIFEST_PATH = SVG_OUT_DIR / "manifest.json"
MATH_SVG_OUT_DIR = ROOT / "assets/icons/sources/palette-math"
MATH_SOURCE_MANIFEST_PATH = MATH_SVG_OUT_DIR / "manifest.json"
SIDEBAR_MATH_DIR = ROOT / "assets/icons/sources/sidebar-math"
SIDEBAR_MATH_MANIFEST_PATH = SIDEBAR_MATH_DIR / "manifest.json"
RUST_SOURCE_DIR = ROOT / "apps/desktop/src/palette/svg_sources"

ICON_W = 40
ICON_H = 26
PAD = 1
SCALE = 2
GRID_COLS = 24
COLOR = "#FFFFFF"


@dataclass(frozen=True)
class CatalogEntry:
    id: str
    group: str
    tid: str
    label: str
    source: str
    glyph: str | None


def unescape_rust_str(raw: str) -> str:
    def repl(m: re.Match[str]) -> str:
        esc = m.group(1)
        if esc == "\\":
            return "\\"
        if esc == '"':
            return '"'
        if esc == "'":
            return "'"
        if esc == "n":
            return "\n"
        if esc == "r":
            return "\r"
        if esc == "t":
            return "\t"
        if esc.startswith("u{") and esc.endswith("}"):
            return chr(int(esc[2:-1], 16))
        raise ValueError(f"Unsupported Rust escape: \\{esc}")

    return re.sub(r'\\(\\|"|\x27|n|r|t|u\{[0-9a-fA-F]+\})', repl, raw)


def parse_catalog() -> list[CatalogEntry]:
    text = CATALOG_PATH.read_text(encoding="utf-8")
    body = text.split("catalog! {", 1)[1]
    syms_block = body.split("symbols: [", 1)[1].split("parser_symbols: [", 1)[0]
    tmpls_block = body.split("templates: [", 1)[1].split("commands: [", 1)[0]

    entries: list[CatalogEntry] = []
    # Skip completion metadata and honor template artwork overrides as in PALETTE.
    sym_re = re.compile(r'\("([^"]+)",\s*"([^"]+)",\s*"([^"]+)",\s*"([^"]+)",\s*"[^"]+"\s*=>')
    tmpl_re = re.compile(r'\("([^"]+)",\s*"([^"]+)",\s*"([^"]+)",\s*"([^"]+)"\)(?:\s*=>\s*"([^"]+)")?')

    for group, name, glyph, label in sym_re.findall(syms_block):
        entries.append(
            CatalogEntry(
                id=f"symbol-{name}",
                group=group,
                tid=name,
                label=unescape_rust_str(label),
                source=f"\\{name}",
                glyph=unescape_rust_str(glyph),
            )
        )
    for tid, group, label, source, palette_source in tmpl_re.findall(tmpls_block):
        entries.append(
            CatalogEntry(
                id=f"{group}-{tid}",
                group=group,
                tid=tid,
                label=unescape_rust_str(label),
                source=unescape_rust_str(palette_source or source),
                glyph=None,
            )
        )
    return entries


def svg_stems_for_entries(entries: list[CatalogEntry]) -> dict[str, str]:
    """Map each catalog entry ID to a case-insensitive-unique SVG filename stem."""
    buckets: dict[str, list[CatalogEntry]] = defaultdict(list)
    for entry in entries:
        buckets[entry.id.lower()].append(entry)

    stems: dict[str, str] = {}
    for bucket in buckets.values():
        if len(bucket) == 1:
            entry = bucket[0]
            stems[entry.id] = entry.id
            continue

        non_lower = [entry for entry in bucket if entry.tid != entry.tid.lower()]
        for entry in bucket:
            if entry.tid == entry.tid.lower():
                stems[entry.id] = entry.id
            elif len(non_lower) == 1:
                stems[entry.id] = f"{entry.id}--cap"
            else:
                short_hash = hashlib.sha1(entry.id.encode("utf-8")).hexdigest()[:6]
                stems[entry.id] = f"{entry.id}--{short_hash}"

    if len({stem.lower() for stem in stems.values()}) != len(entries):
        raise RuntimeError("SVG filename stems still have case-insensitive collisions")
    return stems


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sha256_svg(path: Path) -> str:
    return hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()


def png_dimensions_rgba(path: Path) -> tuple[int, int, int]:
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path} is not a valid PNG")
    length, chunk_type = struct.unpack(">I4s", data[8:16])
    if chunk_type != b"IHDR" or length != 13:
        raise ValueError(f"{path} missing IHDR chunk")
    width, height, _bit_depth, color_type, *_ = struct.unpack(">IIBBBBB", data[16:29])
    return width, height, color_type


# ---------------------------------------------------------------------------
# SVG Path Bounding Box Parser (for normalizing font-to-path output)
# ---------------------------------------------------------------------------

TOKEN_RE = re.compile(r"[MmLlHhVvCcQqSsTtZz]|[-+]?(?:\d*\.\d+|\d+)(?:[eE][-+]?\d+)?")


def cubic_point(p0: float, p1: float, p2: float, p3: float, t: float) -> float:
    mt = 1.0 - t
    return mt * mt * mt * p0 + 3 * mt * mt * t * p1 + 3 * mt * t * t * p2 + t * t * t * p3


def quad_point(p0: float, p1: float, p2: float, t: float) -> float:
    mt = 1.0 - t
    return mt * mt * p0 + 2 * mt * t * p1 + t * t * p2


def path_bbox(d: str) -> tuple[float, float, float, float]:
    tokens = TOKEN_RE.findall(d)
    idx = 0
    cmd = ""
    cx = cy = sx = sy = 0.0
    prev_cx = prev_cy = 0.0
    prev_cmd = ""
    min_x = min_y = float("inf")
    max_x = max_y = float("-inf")

    def add_pt(x: float, y: float) -> None:
        nonlocal min_x, min_y, max_x, max_y
        if x < min_x:
            min_x = x
        if y < min_y:
            min_y = y
        if x > max_x:
            max_x = x
        if y > max_y:
            max_y = y

    def next_num() -> float:
        nonlocal idx
        v = float(tokens[idx])
        idx += 1
        return v

    while idx < len(tokens):
        tok = tokens[idx]
        if tok.isalpha():
            cmd = tok
            idx += 1
            if cmd in ("Z", "z"):
                cx, cy = sx, sy
                prev_cmd = cmd
                continue
        rel = cmd.islower()
        op = cmd.upper()
        if op == "M":
            nx, ny = next_num(), next_num()
            if rel:
                nx += cx
                ny += cy
            cx, cy = nx, ny
            sx, sy = nx, ny
            add_pt(cx, cy)
            cmd = "l" if rel else "L"
            prev_cmd = op
        elif op == "L":
            nx, ny = next_num(), next_num()
            if rel:
                nx += cx
                ny += cy
            cx, cy = nx, ny
            add_pt(cx, cy)
            prev_cmd = op
        elif op == "H":
            nx = next_num()
            if rel:
                nx += cx
            cx = nx
            add_pt(cx, cy)
            prev_cmd = op
        elif op == "V":
            ny = next_num()
            if rel:
                ny += cy
            cy = ny
            add_pt(cx, cy)
            prev_cmd = op
        elif op == "C":
            x1, y1 = next_num(), next_num()
            x2, y2 = next_num(), next_num()
            x3, y3 = next_num(), next_num()
            if rel:
                x1 += cx
                y1 += cy
                x2 += cx
                y2 += cy
                x3 += cx
                y3 += cy
            for step in range(1, 9):
                t = step / 8.0
                add_pt(cubic_point(cx, x1, x2, x3, t), cubic_point(cy, y1, y2, y3, t))
            prev_cx, prev_cy = x2, y2
            cx, cy = x3, y3
            prev_cmd = op
        elif op == "S":
            rx1 = 2 * cx - prev_cx if prev_cmd in ("C", "S") else cx
            ry1 = 2 * cy - prev_cy if prev_cmd in ("C", "S") else cy
            x2, y2 = next_num(), next_num()
            x3, y3 = next_num(), next_num()
            if rel:
                x2 += cx
                y2 += cy
                x3 += cx
                y3 += cy
            for step in range(1, 9):
                t = step / 8.0
                add_pt(cubic_point(cx, rx1, x2, x3, t), cubic_point(cy, ry1, y2, y3, t))
            prev_cx, prev_cy = x2, y2
            cx, cy = x3, y3
            prev_cmd = op
        elif op == "Q":
            x1, y1 = next_num(), next_num()
            x2, y2 = next_num(), next_num()
            if rel:
                x1 += cx
                y1 += cy
                x2 += cx
                y2 += cy
            for step in range(1, 7):
                t = step / 6.0
                add_pt(quad_point(cx, x1, x2, t), quad_point(cy, y1, y2, t))
            prev_cx, prev_cy = x1, y1
            cx, cy = x2, y2
            prev_cmd = op
        elif op == "T":
            rx1 = 2 * cx - prev_cx if prev_cmd in ("Q", "T") else cx
            ry1 = 2 * cy - prev_cy if prev_cmd in ("Q", "T") else cy
            x2, y2 = next_num(), next_num()
            if rel:
                x2 += cx
                y2 += cy
            for step in range(1, 7):
                t = step / 6.0
                add_pt(quad_point(cx, rx1, x2, t), quad_point(cy, ry1, y2, t))
            prev_cx, prev_cy = rx1, ry1
            cx, cy = x2, y2
            prev_cmd = op
        else:
            raise ValueError(f"Unsupported SVG path command {cmd!r} in {d[:80]}")
    if min_x == float("inf"):
        raise ValueError(f"Empty path bbox for {d[:80]}")
    return min_x, min_y, max_x, max_y


# ---------------------------------------------------------------------------
# Font-to-Path Extraction (Scoped to assets/fonts)
# ---------------------------------------------------------------------------

def extract_font_paths(
    specs: dict[str, builders.TextSpec | math_builders.TextSpec],
) -> dict[str, tuple[str, tuple[float, float, float, float]]]:
    if not specs:
        return {}
    if not shutil.which("inkscape"):
        raise RuntimeError("inkscape is required to convert bundled font glyphs to SVG paths")

    with tempfile.TemporaryDirectory(prefix="eqntide-fontpath-") as tmp:
        t = Path(tmp)
        fc_path = t / "fonts.conf"
        fc_path.write_text(
            f"""<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>{FONT_DIR.resolve()}</dir>
</fontconfig>
""",
            encoding="utf-8",
        )
        texts: list[str] = [
            '<text id="txt-notdef" x="0" y="0" style="font-family:\'STIX Two Math\';font-size:18.50px">'
            + html.escape("\uFFFD")
            + "</text>"
        ]
        for idx, spec in enumerate(specs.values()):
            style_parts = [
                f"font-family:'{spec.family}'",
                f"font-size:{spec.base_size:.2f}px",
            ]
            if spec.italic:
                style_parts.append("font-style:italic")
            if spec.bold:
                style_parts.append("font-weight:bold")
            texts.append(
                f'<text id="txt-{idx}" data-key="{html.escape(spec.key)}" x="0" y="0" '
                f'style="{";".join(style_parts)}">{html.escape(spec.text)}</text>'
            )
        in_svg = t / "texts.svg"
        out_svg = t / "paths.svg"
        in_svg.write_text(
            '<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">'
            + "".join(texts)
            + "</svg>\n",
            encoding="utf-8",
        )
        env = {"PATH": "/usr/local/bin:/usr/bin:/bin", "HOME": str(t), "FONTCONFIG_FILE": str(fc_path)}
        subprocess.run(
            [
                "inkscape",
                str(in_svg),
                "--export-text-to-path",
                "--export-plain-svg",
                f"--export-filename={out_svg}",
            ],
            env=env,
            check=True,
            capture_output=True,
        )
        tree = ET.fromstring(out_svg.read_text(encoding="utf-8"))
        ns_svg = "{http://www.w3.org/2000/svg}"
        by_id: dict[str, ET.Element] = {}
        for elem in tree.iter():
            eid = elem.attrib.get("id")
            if eid and eid.startswith("txt-"):
                by_id[eid] = elem

        def extract_d(elem: ET.Element | None) -> str:
            if elem is None:
                return ""
            if elem.tag in ("path", f"{ns_svg}path"):
                d_parts = [elem.attrib.get("d", "")]
            else:
                d_parts = [
                    child.attrib["d"]
                    for child in elem.iter()
                    if child.tag in ("path", f"{ns_svg}path") and "d" in child.attrib
                ]
            return " ".join(part for part in d_parts if part.strip())

        notdef_d = extract_d(by_id.get("txt-notdef"))
        result: dict[str, tuple[str, tuple[float, float, float, float]]] = {}
        for idx, spec in enumerate(specs.values()):
            elem = by_id.get(f"txt-{idx}")
            if elem is None:
                raise RuntimeError(f"Inkscape did not emit path for text key {spec.key!r}")
            combined_d = extract_d(elem)
            if not combined_d:
                raise RuntimeError(f"Empty glyph path for {spec.key!r} ({spec.text!r})")
            if spec.family == "STIX Two Math" and notdef_d and combined_d == notdef_d and spec.text != "\uFFFD":
                raise RuntimeError(f"Missing STIX Two Math glyph (.notdef) for {spec.key!r} ({spec.text!r})")
            result[spec.key] = (combined_d, path_bbox(combined_d))
        return result


def place_font_path(
    d: str,
    bbox: tuple[float, float, float, float],
    placement: builders.TextPlacement | math_builders.TextPlacement,
) -> str:
    min_x, min_y, max_x, max_y = bbox
    bw = max(max_x - min_x, 1e-3)
    bh = max(max_y - min_y, 1e-3)
    stretch_x = getattr(placement, "stretch_x", 1.0)
    scale = min(1.0, placement.max_w / (bw * stretch_x), placement.max_h / bh)
    scale_x = scale * stretch_x
    scale_y = scale
    gx = (min_x + max_x) / 2.0
    gy = (min_y + max_y) / 2.0
    tx = placement.cx - gx * scale_x
    ty = placement.baseline_y if placement.align == "baseline" else placement.cy - gy * scale_y
    if abs(scale_x - 1.0) < 1e-4 and abs(scale_y - 1.0) < 1e-4:
        transform = f"translate({builders.fmt(tx)} {builders.fmt(ty)})"
    elif abs(scale_x - scale_y) < 1e-4:
        transform = f"translate({builders.fmt(tx)} {builders.fmt(ty)}) scale({builders.fmt(scale_x)})"
    else:
        transform = (
            f"translate({builders.fmt(tx)} {builders.fmt(ty)}) "
            f"scale({builders.fmt(scale_x)} {builders.fmt(scale_y)})"
        )
    optical_stroke = getattr(placement, "optical_stroke", 0.0)
    if optical_stroke > 0.0:
        filled = math_builders.svg_filled_path(d, optical_stroke=optical_stroke)
    else:
        filled = builders.svg_filled_path(d)
    glyph_el = f'<g transform="{transform}">{filled}</g>'
    vinculum_to_x = getattr(placement, "vinculum_to_x", None)
    if vinculum_to_x is None:
        return glyph_el
    placed_right_x = tx + max_x * scale
    placed_top_y = ty + min_y * scale
    bar_thick = bh * scale * (1.36 / 23.74)
    bar_cy = placed_top_y + bar_thick / 2.0
    vinculum_sw = getattr(placement, "vinculum_sw", math_builders.MATH_STROKE_MID)
    vinculum_el = math_builders.svg_path(
        f"M{math_builders.fmt(placed_right_x - 0.6)} {math_builders.fmt(bar_cy)} "
        f"H{math_builders.fmt(vinculum_to_x)}",
        sw=vinculum_sw,
    )
    return glyph_el + vinculum_el


# ---------------------------------------------------------------------------
# Atlas Renderer
# ---------------------------------------------------------------------------

def detect_renderer() -> str:
    for cmd in ("resvg", "rsvg-convert"):
        if shutil.which(cmd):
            return cmd
    try:
        import cairosvg  # noqa: F401
        return "cairosvg"
    except ImportError:
        pass
    for cmd in ("inkscape", "magick"):
        if shutil.which(cmd):
            return cmd
    raise RuntimeError("No SVG-to-PNG renderer found")


def render_sheet_png(renderer: str, sheet_svg: Path, out_png: Path, width_px: int, height_px: int) -> None:
    out_png.parent.mkdir(parents=True, exist_ok=True)
    if renderer == "resvg":
        subprocess.run(
            ["resvg", "-w", str(width_px), "-h", str(height_px), str(sheet_svg), str(out_png)],
            check=True,
            capture_output=True,
        )
    elif renderer == "rsvg-convert":
        subprocess.run(
            ["rsvg-convert", "-w", str(width_px), "-h", str(height_px), "-o", str(out_png), str(sheet_svg)],
            check=True,
            capture_output=True,
        )
    elif renderer == "cairosvg":
        import cairosvg
        cairosvg.svg2png(
            url=str(sheet_svg),
            write_to=str(out_png),
            output_width=width_px,
            output_height=height_px,
        )
    elif renderer == "inkscape":
        subprocess.run(
            [
                "inkscape",
                str(sheet_svg),
                "--export-type=png",
                f"--export-filename={out_png}",
                "-w",
                str(width_px),
                "-h",
                str(height_px),
            ],
            check=True,
            capture_output=True,
        )
    elif renderer == "magick":
        subprocess.run(
            ["magick", "-background", "none", str(sheet_svg), "-resize", f"{width_px}x{height_px}", str(out_png)],
            check=True,
            capture_output=True,
        )
    else:
        raise ValueError(renderer)

    w, h, color_type = png_dimensions_rgba(out_png)
    if (w, h, color_type) != (width_px, height_px, 6):
        raise RuntimeError(f"Expected {width_px}x{height_px} RGBA (6), got {w}x{h} ({color_type})")


def build_sheet_svg(
    elements_list: list[list[str]],
    sheet_w_dip: int,
    sheet_h_dip: int,
    *,
    icon_w: int = ICON_W,
    icon_h: int = ICON_H,
    stroke_main: float = builders.STROKE_MAIN,
    grid_cols: int = GRID_COLS,
) -> str:
    slot_w = icon_w + 2 * PAD
    slot_h = icon_h + 2 * PAD
    sheet_groups: list[str] = []
    for idx, full_els in enumerate(elements_list):
        col = idx % grid_cols
        row = idx // grid_cols
        cell_x_dip = col * slot_w + PAD
        cell_y_dip = row * slot_h + PAD
        inner_body = "".join(full_els).replace("currentColor", COLOR)
        sheet_groups.append(
            f'<g transform="translate({cell_x_dip} {cell_y_dip})" '
            f'stroke="{COLOR}" stroke-width="{builders.fmt(stroke_main)}" '
            f'stroke-linecap="round" stroke-linejoin="round">{inner_body}</g>'
        )
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{sheet_w_dip}" height="{sheet_h_dip}" '
        f'viewBox="0 0 {sheet_w_dip} {sheet_h_dip}" fill="none">'
        + "".join(sheet_groups)
        + "</svg>\n"
    )


def center_elements(
    items: list[object],
    elements_list: list[list[str]],
    renderer: str,
    *,
    icon_w: int = ICON_W,
    icon_h: int = ICON_H,
    stroke_main: float = builders.STROKE_MAIN,
    grid_cols: int = GRID_COLS,
    keep_baseline_fn=None,
) -> list[list[str]]:
    from PIL import Image

    slot_w = icon_w + 2 * PAD
    slot_h = icon_h + 2 * PAD
    rows = max(1, math.ceil(len(items) / grid_cols))
    sheet_w_dip = grid_cols * slot_w
    sheet_h_dip = rows * slot_h
    sheet_w_px = sheet_w_dip * SCALE
    sheet_h_px = sheet_h_dip * SCALE

    with tempfile.TemporaryDirectory(prefix="eqntide-palette-center-") as tmp:
        pass1_svg = Path(tmp) / "pass1.svg"
        pass1_png = Path(tmp) / "pass1.png"
        pass1_svg.write_text(
            build_sheet_svg(
                elements_list,
                sheet_w_dip,
                sheet_h_dip,
                icon_w=icon_w,
                icon_h=icon_h,
                stroke_main=stroke_main,
                grid_cols=grid_cols,
            ),
            encoding="utf-8",
        )
        render_sheet_png(renderer, pass1_svg, pass1_png, sheet_w_px, sheet_h_px)
        img = Image.open(pass1_png).convert("RGBA")

    centered: list[list[str]] = []
    for idx, (item, full_els) in enumerate(zip(items, elements_list)):
        col = idx % grid_cols
        row = idx // grid_cols
        x0_px = (col * slot_w + PAD) * SCALE
        y0_px = (row * slot_h + PAD) * SCALE
        cell = img.crop((x0_px, y0_px, x0_px + icon_w * SCALE, y0_px + icon_h * SCALE))
        bbox = cell.getbbox()
        if bbox is None:
            centered.append(full_els)
            continue
        bx0, by0, bx1, by1 = bbox
        cx_dip = (bx0 + bx1) / (2.0 * SCALE)
        cy_dip = (by0 + by1) / (2.0 * SCALE)
        dx = round(icon_w / 2.0 - cx_dip, 2)
        keep_baseline_y = keep_baseline_fn(item) if keep_baseline_fn is not None else False
        dy = 0.0 if keep_baseline_y else round(icon_h / 2.0 - cy_dip, 2)
        if abs(dx) < 0.2:
            dx = 0.0
        if abs(dy) < 0.2:
            dy = 0.0
        if dx == 0.0 and dy == 0.0:
            centered.append(full_els)
        else:
            centered.append([f'<g transform="translate({builders.fmt(dx)} {builders.fmt(dy)})">{"".join(full_els)}</g>'])
    return centered


def _render_centered_palette_svgs(
    entries: list[CatalogEntry],
    svg_stems: dict[str, str],
    out_dir: Path,
    builder_mod,
    renderer: str,
) -> None:
    builder_mod.FONT_SPECS.clear()
    planned = []
    for entry in entries:
        els, placements = builder_mod.build_entry(entry.group, entry.tid, entry.glyph)
        planned.append((entry, els, placements))

    font_paths = extract_font_paths(builder_mod.FONT_SPECS)

    out_dir.mkdir(parents=True, exist_ok=True)
    expected_files = {f"{svg_stems[entry.id]}.svg" for entry in entries}
    for old_svg in out_dir.glob("*.svg"):
        if old_svg.name not in expected_files:
            old_svg.unlink()

    raw_elements: list[list[str]] = []
    for _entry, els, placements in planned:
        full_els = list(els)
        for placement in placements:
            d, bbox = font_paths[placement.key]
            full_els.append(place_font_path(d, bbox, placement))
        raw_elements.append(full_els)

    centered_elements = center_elements(
        entries,
        raw_elements,
        renderer,
        icon_w=ICON_W,
        icon_h=ICON_H,
        stroke_main=builder_mod.STROKE_MAIN,
        grid_cols=GRID_COLS,
        keep_baseline_fn=lambda entry: entry.group == "Functions" or entry.id == "symbol-ldots",
    )

    for entry, full_els in zip(entries, centered_elements):
        svg_path = out_dir / f"{svg_stems[entry.id]}.svg"
        atomic_write(svg_path, builder_mod.wrap_svg(full_els))


def _render_centered_sidebar_math_svgs(renderer: str) -> None:
    icon_names = list(math_builders.SIDEBAR_ICONS)
    math_builders.FONT_SPECS.clear()
    planned = []
    for name in icon_names:
        els, placements = math_builders.build_sidebar_icon(name)
        planned.append((name, els, placements))

    font_paths = extract_font_paths(math_builders.FONT_SPECS)

    SIDEBAR_MATH_DIR.mkdir(parents=True, exist_ok=True)
    expected_files = {f"{name}.svg" for name in icon_names}
    for old_svg in SIDEBAR_MATH_DIR.glob("*.svg"):
        if old_svg.name not in expected_files:
            old_svg.unlink()

    raw_elements: list[list[str]] = []
    for _name, els, placements in planned:
        full_els = list(els)
        for placement in placements:
            d, bbox = font_paths[placement.key]
            full_els.append(place_font_path(d, bbox, placement))
        raw_elements.append(full_els)

    centered_elements = center_elements(
        icon_names,
        raw_elements,
        renderer,
        icon_w=int(math_builders.SIDEBAR_W),
        icon_h=int(math_builders.SIDEBAR_H),
        stroke_main=math_builders.MATH_STROKE_MAIN,
        grid_cols=len(icon_names),
    )

    for name, full_els in zip(icon_names, centered_elements):
        svg_path = SIDEBAR_MATH_DIR / f"{name}.svg"
        atomic_write(svg_path, math_builders.wrap_sidebar_svg(full_els))


def generate_all(*, include_outline: bool = False) -> None:
    entries = parse_catalog()
    svg_stems = svg_stems_for_entries(entries)
    renderer = detect_renderer()

    outline_missing = not SOURCE_MANIFEST_PATH.is_file() or any(
        not (SVG_OUT_DIR / f"{stem}.svg").is_file() for stem in svg_stems.values()
    )
    if include_outline or outline_missing:
        _render_centered_palette_svgs(entries, svg_stems, SVG_OUT_DIR, builders, renderer)

    _render_centered_palette_svgs(entries, svg_stems, MATH_SVG_OUT_DIR, math_builders, renderer)
    _render_centered_sidebar_math_svgs(renderer)

    write_source_mapping(entries)
    write_math_manifests(entries)
    print(
        f"Generated {len(entries)} math palette SVGs, {len(math_builders.SIDEBAR_ICONS)} "
        f"sidebar math SVGs, and embedded source mappings using {renderer}."
    )


def atomic_write(path: Path, content: str) -> None:
    """Replace generated text using a temporary file in the destination directory."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False) as temporary:
        temporary_path = Path(temporary.name)
        try:
            temporary.write(content)
            temporary.close()
            temporary_path.replace(path)
        finally:
            temporary_path.unlink(missing_ok=True)


def parse_ui_group_icons() -> list[str]:
    text = PALETTE_RS_PATH.read_text(encoding="utf-8")
    body = text.split("pub const UI_GROUPS", 1)[1].split("];", 1)[0]
    return re.findall(r'icons:\s*&\[\s*"([^"]+)"\s*\]', body)


def build_palette_manifest(entries: list[CatalogEntry], svg_dir: Path) -> dict[str, object]:
    stems = svg_stems_for_entries(entries)
    return {
        "icon_width": ICON_W,
        "icon_height": ICON_H,
        "entries": [
            {
                "id": entry.id,
                "source": entry.source,
                "svg": f"{stems[entry.id]}.svg",
                "svg_sha256": sha256_svg(svg_dir / f"{stems[entry.id]}.svg"),
            }
            for entry in entries
        ],
    }


def build_sidebar_manifest(icon_names: tuple[str, ...], svg_dir: Path) -> dict[str, object]:
    return {
        "icon_width": int(math_builders.SIDEBAR_W),
        "icon_height": int(math_builders.SIDEBAR_H),
        "entries": [
            {
                "id": name,
                "svg": f"{name}.svg",
                "svg_sha256": sha256_svg(svg_dir / f"{name}.svg"),
            }
            for name in icon_names
        ],
    }


def _emit_rust_chunk_files(
    entries: list[CatalogEntry],
    stems: dict[str, str],
    asset_subdir: str,
    module_prefix: str,
    chunk_size: int = 70,
) -> tuple[list[str], dict[str, str]]:
    chunks = [entries[offset:offset + chunk_size] for offset in range(0, len(entries), chunk_size)]
    modules = [f"{module_prefix}_{index}" for index in range(len(chunks))]
    files: dict[str, str] = {}
    for index, chunk in enumerate(chunks):
        body = "//! Generated bundled palette artwork; do not edit manually.\n\n"
        body += "/// Canonical sources paired with their SVG bytes.\n"
        body += "pub(super) const SOURCES: &[(&str, &[u8])] = &[\n"
        for entry in chunk:
            source_literal = json.dumps(entry.source, ensure_ascii=False)
            asset_path = f"../../../../../assets/icons/sources/{asset_subdir}/{stems[entry.id]}.svg"
            include_line = f'        include_bytes!("{asset_path}"),'
            if len(include_line) > 100:
                include_line = f'        include_bytes!(\n            "{asset_path}"\n        ),'
            body += f'    (\n        {source_literal},\n{include_line}\n    ),\n'
        files[f"{module_prefix}_{index}.rs"] = body + "];\n"
    return modules, files


def rust_source_files(entries: list[CatalogEntry]) -> dict[str, str]:
    stems = svg_stems_for_entries(entries)
    part_modules, part_files = _emit_rust_chunk_files(entries, stems, "palette", "part")
    math_modules, math_files = _emit_rust_chunk_files(entries, stems, "palette-math", "math_part")

    all_modules = math_modules + part_modules
    mod_lines = [f"mod {module};" for module in all_modules]
    body = "\n".join(mod_lines)
    body += "\n\n/// Finds the bundled outline SVG for a canonical catalog source.\n"
    body += "pub(crate) fn source_svg(source: &str) -> Option<&'static [u8]> {\n"
    body += "    [\n" + "".join(f"        {module}::SOURCES,\n" for module in part_modules) + "    ]\n"
    body += "    .into_iter()\n    .flatten()\n    .find_map(|(candidate, bytes)| (*candidate == source).then_some(*bytes))\n}\n"

    body += "\n/// Finds the bundled math-font SVG for a canonical catalog source.\n"
    body += '#[allow(dead_code)]\n'
    body += "pub(crate) fn source_svg_math(source: &str) -> Option<&'static [u8]> {\n"
    body += "    [\n" + "".join(f"        {module}::SOURCES,\n" for module in math_modules) + "    ]\n"
    body += "    .into_iter()\n    .flatten()\n    .find_map(|(candidate, bytes)| (*candidate == source).then_some(*bytes))\n}\n"

    files: dict[str, str] = {
        "mod.rs": (
            "//! Generated palette SVG source lookup; regenerate with scripts/assets/generate_palette_icons.py.\n\n"
            + body
        )
    }
    files.update(part_files)
    files.update(math_files)
    return files


def source_mapping(entries: list[CatalogEntry]) -> tuple[dict[str, object], dict[str, str]]:
    manifest = build_palette_manifest(entries, SVG_OUT_DIR)
    files = rust_source_files(entries)
    return manifest, files


def write_source_mapping(entries: list[CatalogEntry]) -> None:
    manifest, files = source_mapping(entries)
    atomic_write(SOURCE_MANIFEST_PATH, json.dumps(manifest, indent=2) + "\n")
    for name, content in files.items():
        atomic_write(RUST_SOURCE_DIR / name, content)
    for pattern in ("part_*.rs", "math_part_*.rs"):
        for old_module in RUST_SOURCE_DIR.glob(pattern):
            if old_module.name not in files:
                old_module.unlink()


def write_math_manifests(entries: list[CatalogEntry]) -> None:
    math_manifest = build_palette_manifest(entries, MATH_SVG_OUT_DIR)
    atomic_write(MATH_SOURCE_MANIFEST_PATH, json.dumps(math_manifest, indent=2) + "\n")
    sidebar_manifest = build_sidebar_manifest(math_builders.SIDEBAR_ICONS, SIDEBAR_MATH_DIR)
    atomic_write(SIDEBAR_MATH_MANIFEST_PATH, json.dumps(sidebar_manifest, indent=2) + "\n")


def check_svg_artwork(
    svg_path: Path,
    *,
    icon_w: int = ICON_W,
    icon_h: int = ICON_H,
    stroke_widths: set[str] | None = None,
    require_artwork: bool = False,
) -> list[str]:
    try:
        root = ET.parse(svg_path).getroot()
    except ET.ParseError as error:
        return [f"{svg_path}: invalid SVG ({error})"]

    errors: list[str] = []
    svg_namespace = "{http://www.w3.org/2000/svg}"
    if (
        root.tag != f"{svg_namespace}svg"
        or root.get("viewBox") != f"0 0 {icon_w} {icon_h}"
        or root.get("width") != str(icon_w)
        or root.get("height") != str(icon_h)
    ):
        errors.append(f"{svg_path}: expected a {icon_w}x{icon_h} SVG frame")
    if root.find(f".//{svg_namespace}text") is not None:
        errors.append(f"{svg_path}: convert text elements to paths")

    if stroke_widths is None:
        stroke_widths = {
            builders.fmt(builders.STROKE_MAIN),
            builders.fmt(builders.STROKE_MID),
            builders.fmt(builders.STROKE_FINE),
        }

    shape_tags = {
        f"{svg_namespace}path",
        f"{svg_namespace}rect",
        f"{svg_namespace}circle",
        f"{svg_namespace}ellipse",
    }
    has_artwork = False
    for element in root.iter():
        if element.tag in shape_tags:
            has_artwork = True
        stroke_width = element.get("stroke-width")
        if stroke_width is not None and stroke_width not in stroke_widths:
            errors.append(f"{svg_path}: unsupported stroke width {stroke_width!r}")
        for attr in ("stroke", "fill"):
            color = element.get(attr)
            if color is not None and color not in ("currentColor", "none"):
                errors.append(f"{svg_path}: unexpected {attr} color {color!r} (expected currentColor or none)")
    if require_artwork and not has_artwork:
        errors.append(f"{svg_path}: SVG contains no artwork elements")
    return errors


def _check_palette_set(
    label: str,
    entries: list[CatalogEntry],
    svg_stems: dict[str, str],
    svg_dir: Path,
    manifest_path: Path,
    stroke_widths: set[str],
    errors: list[str],
    *,
    require_artwork: bool = False,
) -> dict[str, object] | None:
    if not manifest_path.is_file():
        print(f"ERROR: Missing SVG manifest {manifest_path}", file=sys.stderr)
        return None
    missing_svgs = [
        svg_dir / f"{stem}.svg"
        for stem in svg_stems.values()
        if not (svg_dir / f"{stem}.svg").is_file()
    ]
    if missing_svgs:
        for path in missing_svgs:
            print(f"ERROR: Missing {label} SVG: {path}", file=sys.stderr)
        return None

    meta = json.loads(manifest_path.read_text(encoding="utf-8"))
    expected_manifest = build_palette_manifest(entries, svg_dir)
    if meta != expected_manifest:
        errors.append(f"{label} SVG manifest is stale; regenerate palette sources")

    expected_by_id = {entry.id: entry for entry in entries}
    expected_stems = set(svg_stems.values())
    actual_svgs = {path.stem for path in svg_dir.glob("*.svg")}
    if actual_svgs != expected_stems:
        missing = sorted(expected_stems - actual_svgs)
        extra = sorted(actual_svgs - expected_stems)
        errors.append(f"{label} SVG set mismatch (missing={missing[:5]}, extra={extra[:5]})")

    mapped_entries = meta.get("entries", [])
    mapped_by_id = {item["id"]: item for item in mapped_entries}
    if len(mapped_entries) != len(mapped_by_id) or mapped_by_id.keys() != expected_by_id.keys():
        errors.append(f"{label} SVG mapping entry IDs do not match crates/eqntide/src/catalog/lookup.rs")

    for eid, entry in expected_by_id.items():
        svg_path = svg_dir / f"{svg_stems[eid]}.svg"
        if not svg_path.is_file():
            continue
        errors.extend(
            check_svg_artwork(
                svg_path,
                stroke_widths=stroke_widths,
                require_artwork=require_artwork,
            )
        )
        item = mapped_by_id.get(eid)
        if not item:
            continue
        if item.get("source") != entry.source:
            errors.append(f"{eid}: source mismatch in {label} SVG manifest ({item.get('source')!r} != {entry.source!r})")
        if item.get("svg_sha256") != sha256_svg(svg_path):
            errors.append(f"{eid}: {label} SVG changed since last generation; re-run scripts/assets/generate_palette_icons.py")
    return expected_manifest


def check_all() -> int:
    errors: list[str] = []
    entries = parse_catalog()
    svg_stems = svg_stems_for_entries(entries)

    outline_strokes = {
        builders.fmt(builders.STROKE_MAIN),
        builders.fmt(builders.STROKE_MID),
        builders.fmt(builders.STROKE_FINE),
    }
    math_strokes = {
        math_builders.fmt(math_builders.MATH_STROKE_MAIN),
        math_builders.fmt(math_builders.MATH_STROKE_MID),
        math_builders.fmt(math_builders.MATH_STROKE_FINE),
        math_builders.fmt(math_builders.MATH_STROKE_OPTICAL),
    }

    if (
        _check_palette_set(
            "palette",
            entries,
            svg_stems,
            SVG_OUT_DIR,
            SOURCE_MANIFEST_PATH,
            outline_strokes,
            errors,
        )
        is None
    ):
        return 1

    if (
        _check_palette_set(
            "math palette",
            entries,
            svg_stems,
            MATH_SVG_OUT_DIR,
            MATH_SOURCE_MANIFEST_PATH,
            math_strokes,
            errors,
            require_artwork=True,
        )
        is None
    ):
        return 1

    # Verify sidebar math icons and manifest.
    if PALETTE_RS_PATH.is_file():
        ui_icons = parse_ui_group_icons()
        if ui_icons != list(math_builders.SIDEBAR_ICONS):
            errors.append(
                f"SIDEBAR_ICONS {list(math_builders.SIDEBAR_ICONS)!r} != UI_GROUPS icons {ui_icons!r}"
            )
    if not SIDEBAR_MATH_MANIFEST_PATH.is_file():
        print(f"ERROR: Missing sidebar math manifest {SIDEBAR_MATH_MANIFEST_PATH}", file=sys.stderr)
        return 1
    missing_sidebar = [
        SIDEBAR_MATH_DIR / f"{name}.svg"
        for name in math_builders.SIDEBAR_ICONS
        if not (SIDEBAR_MATH_DIR / f"{name}.svg").is_file()
    ]
    if missing_sidebar:
        for path in missing_sidebar:
            print(f"ERROR: Missing sidebar math SVG: {path}", file=sys.stderr)
        return 1

    sidebar_meta = json.loads(SIDEBAR_MATH_MANIFEST_PATH.read_text(encoding="utf-8"))
    expected_sidebar_meta = build_sidebar_manifest(math_builders.SIDEBAR_ICONS, SIDEBAR_MATH_DIR)
    if sidebar_meta != expected_sidebar_meta:
        errors.append("Sidebar math SVG manifest is stale; regenerate sidebar math sources")
    expected_sidebar_stems = set(math_builders.SIDEBAR_ICONS)
    actual_sidebar_stems = {path.stem for path in SIDEBAR_MATH_DIR.glob("*.svg")}
    if actual_sidebar_stems != expected_sidebar_stems:
        missing = sorted(expected_sidebar_stems - actual_sidebar_stems)
        extra = sorted(actual_sidebar_stems - expected_sidebar_stems)
        errors.append(f"Sidebar math SVG set mismatch (missing={missing[:5]}, extra={extra[:5]})")
    for name in math_builders.SIDEBAR_ICONS:
        svg_path = SIDEBAR_MATH_DIR / f"{name}.svg"
        errors.extend(
            check_svg_artwork(
                svg_path,
                icon_w=int(math_builders.SIDEBAR_W),
                icon_h=int(math_builders.SIDEBAR_H),
                stroke_widths=math_strokes,
                require_artwork=True,
            )
        )

    # Verify embedded Rust modules and ensure no stale chunks remain.
    rust_files = rust_source_files(entries)
    for name, content in rust_files.items():
        path = RUST_SOURCE_DIR / name
        if not path.is_file() or path.read_text(encoding="utf-8") != content:
            errors.append(f"{path}: stale embedded SVG mapping")
    for pattern in ("part_*.rs", "math_part_*.rs"):
        for existing in RUST_SOURCE_DIR.glob(pattern):
            if existing.name not in rust_files:
                errors.append(f"{existing}: stale generated chunk file")

    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1
    print(
        f"Verified {len(entries)} outline palette SVGs, {len(entries)} math palette SVGs, "
        f"{len(math_builders.SIDEBAR_ICONS)} sidebar math SVGs, and embedded source mappings."
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Verify generated SVGs and source mappings match catalog")
    parser.add_argument("--outline", action="store_true", help="Also regenerate outline palette SVGs")
    args = parser.parse_args()
    if args.check:
        return check_all()
    generate_all(include_outline=args.outline)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
