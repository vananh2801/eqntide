"""Validate committed pre-rasterized Tabler icon PNGs, brand icons, palette SVGs, and atlas sync."""

import json
from pathlib import Path
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/assets"))
sys.path.insert(0, str(ROOT / "scripts/packaging"))
import export_brand_icons  # noqa: E402
import generate_palette_icons  # noqa: E402
import package_native  # noqa: E402
import render_icons  # noqa: E402


class RenderedIconsTests(unittest.TestCase):
    def test_brand_pngs_and_ico_are_valid(self):
        self.assertEqual(export_brand_icons.check_all(), 0)

    def test_all_desktop_and_ribbon_pngs_exist_and_match_manifest(self):
        self.assertEqual(render_icons.check_all(), 0)

    def test_expected_icon_counts_and_dimensions(self):
        self.assertEqual(len(render_icons.DESKTOP_ICONS), 28)
        self.assertEqual(len(render_icons.RIBBON_ICONS), 4)
        expected_svgs = set(render_icons.DESKTOP_ICONS) | set(render_icons.RIBBON_ICONS)
        actual_svgs = {p.stem for p in render_icons.SVG_DIR.glob("*.svg")}
        self.assertEqual(actual_svgs, expected_svgs)
        expected_desktop = set(render_icons.DESKTOP_ICONS)
        actual_desktop = {
            path.stem for path in render_icons.DESKTOP_OUT_DIR.glob("*.png")
        }
        self.assertEqual(actual_desktop, expected_desktop)
        manifest = json.loads(render_icons.MANIFEST_PATH.read_text(encoding="utf-8"))
        self.assertEqual(set(manifest["desktop"]), expected_desktop)
        self.assertEqual(set(manifest["ribbon"]), set(render_icons.RIBBON_ICONS))
        for group, name, path, size, _color in render_icons.expected_specs():
            with self.subTest(group=group, name=name):
                self.assertTrue(path.is_file(), f"Missing {path}")
                w, h, color_type = render_icons.png_dimensions_rgba(path)
                self.assertEqual((w, h, color_type), (size, size, 6))

    def test_palette_svgs_and_atlas_match_catalog(self):
        self.assertEqual(generate_palette_icons.check_all(), 0)
        entries = generate_palette_icons.parse_catalog()
        self.assertEqual(len(entries), 524)
        svg_files = list(generate_palette_icons.SVG_OUT_DIR.glob("*.svg"))
        self.assertEqual(len(svg_files), len(entries))
        self.assertEqual(len({p.name.lower() for p in svg_files}), len(entries))

        meta = json.loads(generate_palette_icons.ATLAS_JSON_PATH.read_text(encoding="utf-8"))
        self.assertEqual(meta["icon_width"], 40)
        self.assertEqual(meta["icon_height"], 26)
        self.assertEqual(meta["scale"], 2)
        self.assertEqual(len(meta["entries"]), len(entries))

        w, h, color_type = generate_palette_icons.png_dimensions_rgba(
            generate_palette_icons.ATLAS_PNG_PATH
        )
        self.assertEqual((w, h, color_type), (meta["atlas_width"], meta["atlas_height"], 6))
        for item in meta["entries"]:
            self.assertEqual(item["w"], 80)
            self.assertEqual(item["h"], 52)
            self.assertGreaterEqual(item["x"], 0)
            self.assertGreaterEqual(item["y"], 0)
            self.assertLessEqual(item["x"] + item["w"], w)
            self.assertLessEqual(item["y"] + item["h"], h)

    def test_word_dotm_embeds_distinct_ribbon_icons(self):
        expected = {
            "btnInsertEquation": "images/pencil-plus.png",
            "btnEditEquation": "images/edit.png",
            "btnToggleLatex": "images/tex.png",
            "btnBatchConverter": "images/file-type-docx.png",
        }
        with zipfile.ZipFile(ROOT / "addins/word/EqnTide.dotm") as z:
            names = set(z.namelist())
            ui = ET.fromstring(z.read("customUI/customUI14.xml"))
            rels = ET.fromstring(z.read("customUI/_rels/customUI14.xml.rels"))
            rel_map = {r.attrib["Id"]: r.attrib["Target"] for r in rels}
            ns = {"r": "http://schemas.microsoft.com/office/2009/07/customui"}
            buttons = {btn.attrib["id"]: btn.attrib["image"] for btn in ui.findall(".//r:button", ns)}
            self.assertEqual(set(buttons.keys()), set(expected.keys()))
            for btn_id, target in expected.items():
                rel_id = buttons[btn_id]
                self.assertEqual(rel_map.get(rel_id), target)
                self.assertIn(f"customUI/{target}", names)

    def test_wps_slides_addin_assets_match_generated_ribbon_icons(self):
        assets = ROOT / "addins/wps-slides/assets"
        for name in render_icons.WPS_SLIDES_RIBBON_ICONS:
            with self.subTest(icon=name):
                generated = render_icons.RIBBON_OUT_DIR / f"{name}-32.png"
                mirror = assets / "icons" / f"{name}-32.png"
                self.assertTrue(mirror.is_file(), f"Missing {mirror}")
                self.assertEqual(mirror.read_bytes(), generated.read_bytes())
                self.assertEqual(render_icons.png_dimensions_rgba(mirror), (32, 32, 6))
        self.assertEqual(
            {p.name for p in (assets / "icons").glob("*.png")},
            {f"{name}-32.png" for name in render_icons.WPS_SLIDES_RIBBON_ICONS},
        )
        for size in (32, 64):
            icon = assets / f"icon-{size}.png"
            self.assertTrue(icon.is_file(), f"Missing {icon}")
            width, height, bit_depth, color_type = export_brand_icons.png_info_from_bytes(
                icon.read_bytes(), str(icon)
            )
            self.assertEqual((width, height, bit_depth, color_type), (size, size, 8, 6))

    def test_powerpoint_ppam_embeds_distinct_ribbon_icons(self):
        expected = {
            "btnInsertEquation": "pencil-plus",
            "btnEditEquation": "edit",
            "btnToggleLatex": "tex",
            "btnBatchConverter": "file-type-docx",
        }
        with zipfile.ZipFile(ROOT / "addins/powerpoint/EqnTide.ppam") as z:
            names = set(z.namelist())
            ui = ET.fromstring(z.read("customUI/customUI14.xml"))
            rels = ET.fromstring(z.read("customUI/_rels/customUI14.xml.rels"))
            rel_map = {r.attrib["Id"]: r.attrib["Target"] for r in rels}
            ns = {"r": "http://schemas.microsoft.com/office/2009/07/customui"}
            buttons = {btn.attrib["id"]: btn.attrib["image"] for btn in ui.findall(".//r:button", ns)}
            self.assertEqual(set(buttons.keys()), set(expected.keys()))
            self.assertEqual(len({rel_map[rel_id] for rel_id in buttons.values()}), len(expected))
            for btn_id, icon_name in expected.items():
                with self.subTest(button=btn_id):
                    target = rel_map.get(buttons[btn_id])
                    self.assertEqual(target, f"images/{icon_name}.png")
                    self.assertIn(f"customUI/{target}", names)
                    data = z.read(f"customUI/{target}")
                    width, height, bit_depth, color_type = export_brand_icons.png_info_from_bytes(
                        data, target
                    )
                    self.assertEqual((width, height, bit_depth, color_type), (32, 32, 8, 6))
                    generated = render_icons.RIBBON_OUT_DIR / f"{icon_name}-32.png"
                    self.assertEqual(data, generated.read_bytes())

    def test_package_native_stages_icons_and_license(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            binaries = base / "bin"
            binaries.mkdir()
            for name in ("eqntide-cli", "eqntide-desktop"):
                (binaries / name).write_bytes(b"bin")
            stage = base / "stage"
            stage.mkdir()
            package_native.populate(stage, binaries, windows=False)
            self.assertTrue((stage / "NOTICE").is_file())
            self.assertIn("Tabler Icons", (stage / "NOTICE").read_text(encoding="utf-8"))
            self.assertTrue((stage / "icons/icon.png").is_file())
            self.assertTrue((stage / "icons/icon.ico").is_file())
            self.assertTrue((stage / "icons/tabler-LICENSE.txt").is_file())
            self.assertFalse((stage / "icons/sources").exists())
            self.assertFalse((stage / "icons/generated").exists())
            self.assertTrue((stage / "wps-addin/assets/icons/pencil-plus-32.png").is_file())
            self.assertTrue((stage / "word-template/EqnTide.dotm").is_file())


if __name__ == "__main__":
    unittest.main()
