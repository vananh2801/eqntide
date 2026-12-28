#!/usr/bin/env python3
"""Export Office Ribbon PNGs and verify desktop Tabler SVG sources.

Usage:
  python3 scripts/assets/render_icons.py          # Regenerate PNGs + manifest.json
  python3 scripts/assets/render_icons.py --check  # Verify SVGs, PNGs, dimensions, and hashes

Supported SVG renderers (checked in order when regenerating):
  resvg, rsvg-convert, cairosvg (Python), inkscape, magick
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
SVG_DIR = ROOT / "assets/icons/sources/tabler"
RIBBON_OUT_DIR = ROOT / "assets/icons/generated/office-ribbon"
WPS_SHARED_RIBBON_OUT_DIR = ROOT / "addins/shared/wps/assets/icons"
WPS_RIBBON_OUT_DIR = ROOT / "addins/wps-docs/assets/icons"
WPS_SLIDES_RIBBON_OUT_DIR = ROOT / "addins/wps-slides/assets/icons"
MANIFEST_PATH = RIBBON_OUT_DIR / "manifest.json"

RIBBON_SIZE = 32
RIBBON_COLOR = "#1D78B8"

SIDEBAR_CATEGORY_ICONS = (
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

DESKTOP_ICONS = (
    *SIDEBAR_CATEGORY_ICONS,
    # Dropdown indicators
    "caret-down",
    "caret-up",
    # Status bar navigation
    "pencil",
    "layout-sidebar-left-expand",
    "layout-sidebar-left-collapse",
    "file-type-docx",
    "geometry",
    "settings",
    "info-circle",
    # Footer history controls
    "arrow-back-up",
    "arrow-forward-up",
    # Pinned formulas
    "pin",
    "pin-pinned",
    "trash",
    "grip-vertical",
    # TikZ workspace
    "eye",
    "template",
    # Secondary views & Batch DOCX
    "chevron-left",
    "file",
    "folder",
    "folder-open",
    # About metadata
    "user",
    "license",
    "brand-github",
)

RIBBON_ICONS = (
    "pencil-plus",
    "edit",
    "tex",
    "photo-plus",
    "photo-edit",
    "photo-code",
    "file-type-docx",
)

# Ribbon icons mirrored into the WPS Presentation add-in.
WPS_SLIDES_RIBBON_ICONS = (
    "pencil-plus",
    "edit",
    "tex",
    "photo-plus",
    "photo-edit",
    "photo-code",
    "file-type-docx",
)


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
    raise RuntimeError(
        "No SVG-to-PNG renderer found. Install resvg, librsvg (rsvg-convert), "
        "cairosvg, inkscape, or ImageMagick."
    )


def prepare_svg_text(svg_path: Path, color: str) -> str:
    return svg_path.read_text(encoding="utf-8").replace("currentColor", color)


def render_svg_to_png(
    renderer: str,
    svg_path: Path,
    png_path: Path,
    size: int,
    color: str,
    tmp_dir: Path,
) -> None:
    svg_text = prepare_svg_text(svg_path, color)
    colored_svg = tmp_dir / f"{svg_path.stem}-{size}.svg"
    colored_svg.write_text(svg_text, encoding="utf-8")
    png_path.parent.mkdir(parents=True, exist_ok=True)

    if renderer == "resvg":
        subprocess.run(
            ["resvg", "-w", str(size), "-h", str(size), str(colored_svg), str(png_path)],
            check=True,
            capture_output=True,
        )
    elif renderer == "rsvg-convert":
        subprocess.run(
            ["rsvg-convert", "-w", str(size), "-h", str(size), "-o", str(png_path), str(colored_svg)],
            check=True,
            capture_output=True,
        )
    elif renderer == "cairosvg":
        import cairosvg
        cairosvg.svg2png(bytestring=svg_text.encode("utf-8"), write_to=str(png_path), output_width=size, output_height=size)
    elif renderer == "inkscape":
        subprocess.run(
            [
                "inkscape",
                str(colored_svg),
                "--export-type=png",
                f"--export-filename={png_path}",
                "-w",
                str(size),
                "-h",
                str(size),
            ],
            check=True,
            capture_output=True,
        )
    elif renderer == "magick":
        subprocess.run(
            ["magick", "-background", "none", str(colored_svg), "-resize", f"{size}x{size}", str(png_path)],
            check=True,
            capture_output=True,
        )
    else:
        raise ValueError(f"Unsupported renderer: {renderer}")

    w, h, color_type = png_dimensions_rgba(png_path)
    if (w, h, color_type) != (size, size, 6):
        raise RuntimeError(f"Rendered {png_path} as {w}x{h} color_type={color_type}, expected {size}x{size} RGBA (6)")


def expected_specs() -> list[tuple[str, str, Path, int, str]]:
    specs: list[tuple[str, str, Path, int, str]] = []
    for name in RIBBON_ICONS:
        specs.append(("ribbon", name, RIBBON_OUT_DIR / f"{name}-32.png", RIBBON_SIZE, RIBBON_COLOR))
    return specs


def generate_all() -> None:
    renderer = detect_renderer()
    manifest: dict[str, dict[str, dict[str, object]]] = {"ribbon": {}}
    WPS_SHARED_RIBBON_OUT_DIR.mkdir(parents=True, exist_ok=True)
    WPS_RIBBON_OUT_DIR.mkdir(parents=True, exist_ok=True)
    WPS_SLIDES_RIBBON_OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="eqntide-icons-") as tmp:
        tmp_dir = Path(tmp)
        for group, name, out_path, size, color in expected_specs():
            svg_path = SVG_DIR / f"{name}.svg"
            if not svg_path.is_file():
                raise FileNotFoundError(f"Missing source SVG: {svg_path}")
            render_svg_to_png(renderer, svg_path, out_path, size, color, tmp_dir)
            entry: dict[str, object] = {
                "path": out_path.relative_to(ROOT).as_posix(),
                "size": size,
                "color": color,
                "svg_sha256": sha256_svg(svg_path),
                "png_sha256": sha256_file(out_path),
            }
            if group == "ribbon":
                shutil.copy2(out_path, WPS_SHARED_RIBBON_OUT_DIR / out_path.name)
                mirror_path = WPS_RIBBON_OUT_DIR / out_path.name
                shutil.copy2(out_path, mirror_path)
                entry["mirror_path"] = mirror_path.relative_to(ROOT).as_posix()
                if name in WPS_SLIDES_RIBBON_ICONS:
                    slides_path = WPS_SLIDES_RIBBON_OUT_DIR / out_path.name
                    shutil.copy2(out_path, slides_path)
                    entry["slides_mirror_path"] = slides_path.relative_to(ROOT).as_posix()
            manifest[group][name] = entry
    MANIFEST_PATH.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=MANIFEST_PATH.parent, delete=False) as temporary:
        temporary_path = Path(temporary.name)
        try:
            temporary.write(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
            temporary.close()
            temporary_path.replace(MANIFEST_PATH)
        finally:
            temporary_path.unlink(missing_ok=True)
    print(f"Verified desktop SVG sources and rendered {len(RIBBON_ICONS)} ribbon icons using {renderer}.")


def check_all() -> int:
    errors: list[str] = []
    if not MANIFEST_PATH.is_file():
        print(f"ERROR: Missing manifest {MANIFEST_PATH}", file=sys.stderr)
        return 1
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    for name in DESKTOP_ICONS:
        source = SVG_DIR / f"{name}.svg"
        try:
            root = ET.parse(source).getroot()
            if root.tag != "{http://www.w3.org/2000/svg}svg":
                errors.append(f"Invalid desktop SVG root: {source}")
        except (OSError, ET.ParseError) as error:
            errors.append(f"Missing or invalid desktop SVG: {source} ({error})")

    for group, name, out_path, size, color in expected_specs():
        svg_path = SVG_DIR / f"{name}.svg"
        if not svg_path.is_file():
            errors.append(f"Missing source SVG: {svg_path}")
            continue
        if not out_path.is_file():
            errors.append(f"Missing rendered PNG: {out_path}")
            continue
        w, h, color_type = png_dimensions_rgba(out_path)
        if (w, h, color_type) != (size, size, 6):
            errors.append(f"{out_path}: expected {size}x{size} RGBA (6), got {w}x{h} ({color_type})")
        entry = manifest.get(group, {}).get(name)
        if not entry:
            errors.append(f"{MANIFEST_PATH}: missing manifest entry for {group}/{name}")
            continue
        expected_rel = out_path.relative_to(ROOT).as_posix()
        if entry.get("path") != expected_rel:
            errors.append(f"{group}/{name}: manifest path mismatch ({entry.get('path')!r} != {expected_rel!r})")
        if entry.get("size") != size or entry.get("color") != color:
            errors.append(f"{group}/{name}: manifest metadata mismatch ({entry})")
        if entry.get("svg_sha256") != sha256_svg(svg_path):
            errors.append(f"{group}/{name}: SVG changed since last render; re-run scripts/assets/render_icons.py")
        expected_png_sha = sha256_file(out_path)
        if entry.get("png_sha256") != expected_png_sha:
            errors.append(f"{group}/{name}: PNG checksum mismatch; re-run scripts/assets/render_icons.py")
        if group == "ribbon":
            mirror_path = WPS_RIBBON_OUT_DIR / out_path.name
            expected_mirror_rel = mirror_path.relative_to(ROOT).as_posix()
            if entry.get("mirror_path") != expected_mirror_rel:
                errors.append(
                    f"{group}/{name}: manifest mirror_path mismatch "
                    f"({entry.get('mirror_path')!r} != {expected_mirror_rel!r})"
                )
            if not mirror_path.is_file():
                errors.append(f"Missing WPS ribbon mirror PNG: {mirror_path}")
            elif sha256_file(mirror_path) != expected_png_sha:
                errors.append(f"{group}/{name}: WPS ribbon mirror checksum mismatch ({mirror_path}); re-run scripts/assets/render_icons.py")
            if name in WPS_SLIDES_RIBBON_ICONS:
                slides_path = WPS_SLIDES_RIBBON_OUT_DIR / out_path.name
                expected_slides_rel = slides_path.relative_to(ROOT).as_posix()
                if entry.get("slides_mirror_path") != expected_slides_rel:
                    errors.append(
                        f"{group}/{name}: manifest slides_mirror_path mismatch "
                        f"({entry.get('slides_mirror_path')!r} != {expected_slides_rel!r})"
                    )
                if not slides_path.is_file():
                    errors.append(f"Missing WPS Slides ribbon mirror PNG: {slides_path}")
                elif sha256_file(slides_path) != expected_png_sha:
                    errors.append(
                        f"{group}/{name}: WPS Slides ribbon mirror checksum mismatch ({slides_path}); "
                        "re-run scripts/assets/render_icons.py"
                    )

    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1
    print(f"Verified {len(DESKTOP_ICONS)} desktop SVGs and {len(RIBBON_ICONS)} ribbon icons.")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Verify committed PNGs match source SVGs and manifest")
    args = parser.parse_args()
    if args.check:
        return check_all()
    generate_all()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
