"""Validate native/Ribbon PNGs, desktop SVG sources, and catalog source mappings."""

import json
import contextlib
import io
from pathlib import Path
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
import zipfile
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/assets"))
sys.path.insert(0, str(ROOT / "scripts/packaging"))
import export_brand_icons  # noqa: E402
import generate_palette_icons  # noqa: E402
import math_svg_builders  # noqa: E402
import package_native  # noqa: E402
import render_icons  # noqa: E402


class RenderedIconsTests(unittest.TestCase):
    def test_brand_pngs_and_ico_are_valid(self):
        self.assertEqual(export_brand_icons.check_all(), 0)

    def test_desktop_svgs_and_ribbon_pngs_match_manifest(self):
        self.assertEqual(render_icons.check_all(), 0)

    def test_expected_icon_counts_and_dimensions(self):
        self.assertEqual(len(render_icons.DESKTOP_ICONS), 37)
        for icon in ("geometry", "template", "eye"):
            self.assertIn(icon, render_icons.DESKTOP_ICONS)
        self.assertEqual(len(render_icons.RIBBON_ICONS), 7)
        expected_svgs = set(render_icons.DESKTOP_ICONS) | set(render_icons.RIBBON_ICONS)
        # Batch controls consume these source SVGs without generated PNG variants.
        expected_svgs.update({"square", "square-check", "square-minus", "file-upload",
                              "chevron-right", "chevron-down"})
        actual_svgs = {p.stem for p in render_icons.SVG_DIR.glob("*.svg")}
        self.assertEqual(actual_svgs, expected_svgs)
        manifest = json.loads(render_icons.MANIFEST_PATH.read_text(encoding="utf-8"))
        self.assertEqual(set(manifest), {"ribbon"})
        self.assertEqual(set(manifest["ribbon"]), set(render_icons.RIBBON_ICONS))
        for group, name, path, size, _color in render_icons.expected_specs():
            with self.subTest(group=group, name=name):
                self.assertTrue(path.is_file(), f"Missing {path}")
                w, h, color_type = render_icons.png_dimensions_rgba(path)
                self.assertEqual((w, h, color_type), (size, size, 6))

    def test_palette_svgs_and_source_mapping_match_catalog(self):
        self.assertEqual(generate_palette_icons.check_all(), 0)
        entries = generate_palette_icons.parse_catalog()
        self.assertEqual(len(entries), 525)
        svg_files = list(generate_palette_icons.SVG_OUT_DIR.glob("*.svg"))
        self.assertEqual(len(svg_files), len(entries))
        self.assertEqual(len({p.name.lower() for p in svg_files}), len(entries))

        meta = json.loads(generate_palette_icons.SOURCE_MANIFEST_PATH.read_text(encoding="utf-8"))
        self.assertEqual(meta["icon_width"], 40)
        self.assertEqual(meta["icon_height"], 26)
        self.assertEqual(len(meta["entries"]), len(entries))
        for item in meta["entries"]:
            self.assertTrue((generate_palette_icons.SVG_OUT_DIR / item["svg"]).is_file())
            self.assertTrue(item["svg_sha256"])

    def test_stale_source_mapping_is_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            manifest_path = Path(temporary) / "manifest.json"
            metadata = json.loads(generate_palette_icons.SOURCE_MANIFEST_PATH.read_text())
            metadata["entries"][0]["source"] = "stale-source"
            manifest_path.write_text(json.dumps(metadata))
            with patch.object(generate_palette_icons, "SOURCE_MANIFEST_PATH", manifest_path):
                self.assertEqual(generate_palette_icons.check_all(), 1)

    def test_missing_palette_svg_reports_error_without_traceback(self):
        with tempfile.TemporaryDirectory() as temporary:
            entry = generate_palette_icons.parse_catalog()[0]
            errors = io.StringIO()
            with patch.object(generate_palette_icons, "SVG_OUT_DIR", Path(temporary)), \
                 patch.object(generate_palette_icons, "parse_catalog", return_value=[entry]), \
                 contextlib.redirect_stderr(errors):
                self.assertEqual(generate_palette_icons.check_all(), 1)
            self.assertIn("Missing palette SVG:", errors.getvalue())

    def test_desktop_svg_checker_rejects_malformed_xml(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            (directory / "bad.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg">')
            errors = io.StringIO()
            with patch.object(render_icons, "SVG_DIR", directory), \
                 patch.object(render_icons, "DESKTOP_ICONS", ["bad"]), \
                 patch.object(render_icons, "expected_specs", return_value=[]), \
                 contextlib.redirect_stderr(errors):
                self.assertEqual(render_icons.check_all(), 1)
            self.assertIn("Missing or invalid desktop SVG:", errors.getvalue())

    def test_source_generation_removes_obsolete_rust_chunks(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            obsolete = directory / "part_99.rs"
            obsolete.write_text("obsolete generated code")
            obsolete_math = directory / "math_part_99.rs"
            obsolete_math.write_text("obsolete generated math code")
            entry = generate_palette_icons.parse_catalog()[0]
            with patch.object(generate_palette_icons, "RUST_SOURCE_DIR", directory), \
                 patch.object(generate_palette_icons, "SOURCE_MANIFEST_PATH", directory / "manifest.json"):
                generate_palette_icons.write_source_mapping([entry])
            self.assertFalse(obsolete.exists())
            self.assertFalse(obsolete_math.exists())
            self.assertTrue((directory / "part_0.rs").is_file())
            self.assertTrue((directory / "math_part_0.rs").is_file())
            mod_text = (directory / "mod.rs").read_text(encoding="utf-8")
            self.assertIn("pub(crate) fn source_svg(", mod_text)
            self.assertIn("pub(crate) fn source_svg_math(", mod_text)

    def test_math_palette_and_sidebar_svgs_match_manifests(self):
        entries = generate_palette_icons.parse_catalog()
        self.assertEqual(len(entries), 525)

        math_svgs = list(generate_palette_icons.MATH_SVG_OUT_DIR.glob("*.svg"))
        self.assertEqual(len(math_svgs), len(entries))
        self.assertEqual(len({p.name.lower() for p in math_svgs}), len(entries))

        math_meta = json.loads(generate_palette_icons.MATH_SOURCE_MANIFEST_PATH.read_text(encoding="utf-8"))
        self.assertEqual(math_meta["icon_width"], 40)
        self.assertEqual(math_meta["icon_height"], 26)
        self.assertEqual(len(math_meta["entries"]), len(entries))
        for item in math_meta["entries"]:
            svg_path = generate_palette_icons.MATH_SVG_OUT_DIR / item["svg"]
            self.assertTrue(svg_path.is_file())
            self.assertTrue(item["svg_sha256"])

        ui_icons = generate_palette_icons.parse_ui_group_icons()
        self.assertEqual(len(ui_icons), 13)
        self.assertEqual(ui_icons, list(math_svg_builders.SIDEBAR_ICONS))
        sidebar_svgs = list(generate_palette_icons.SIDEBAR_MATH_DIR.glob("*.svg"))
        self.assertEqual({p.stem for p in sidebar_svgs}, set(ui_icons))

        sidebar_meta = json.loads(generate_palette_icons.SIDEBAR_MATH_MANIFEST_PATH.read_text(encoding="utf-8"))
        self.assertEqual(sidebar_meta["icon_width"], 24)
        self.assertEqual(sidebar_meta["icon_height"], 24)
        self.assertEqual([item["id"] for item in sidebar_meta["entries"]], ui_icons)
        for item in sidebar_meta["entries"]:
            svg_path = generate_palette_icons.SIDEBAR_MATH_DIR / item["svg"]
            self.assertTrue(svg_path.is_file())
            self.assertTrue(item["svg_sha256"])

    def test_stale_math_manifest_and_missing_math_assets_are_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            manifest_path = Path(temporary) / "manifest.json"
            metadata = json.loads(generate_palette_icons.MATH_SOURCE_MANIFEST_PATH.read_text(encoding="utf-8"))
            metadata["entries"][0]["source"] = "stale-math-source"
            manifest_path.write_text(json.dumps(metadata), encoding="utf-8")
            errors = io.StringIO()
            with patch.object(generate_palette_icons, "MATH_SOURCE_MANIFEST_PATH", manifest_path), \
                 contextlib.redirect_stderr(errors):
                self.assertEqual(generate_palette_icons.check_all(), 1)
            self.assertIn("math palette SVG manifest is stale", errors.getvalue())

        with tempfile.TemporaryDirectory() as temporary:
            errors = io.StringIO()
            with patch.object(generate_palette_icons, "MATH_SVG_OUT_DIR", Path(temporary)), \
                 contextlib.redirect_stderr(errors):
                self.assertEqual(generate_palette_icons.check_all(), 1)
            self.assertIn("Missing math palette SVG:", errors.getvalue())

        with tempfile.TemporaryDirectory() as temporary:
            errors = io.StringIO()
            with patch.object(generate_palette_icons, "SIDEBAR_MATH_DIR", Path(temporary)), \
                 contextlib.redirect_stderr(errors):
                self.assertEqual(generate_palette_icons.check_all(), 1)
            self.assertIn("Missing sidebar math SVG:", errors.getvalue())

    def test_word_dotm_embeds_ribbon_button_icons(self):
        expected = {
            "btnInsertEquation": "images/pencil-plus.png",
            "btnEditEquation": "images/edit.png",
            "btnToggleLatex": "images/tex.png",
            "btnBatchConverter": "images/file-type-docx.png",
            "btnInsertTikz": "images/photo-plus.png",
            "btnEditTikz": "images/photo-edit.png",
            "btnToggleTikz": "images/photo-code.png",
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

    def test_powerpoint_ppam_embeds_ribbon_button_icons(self):
        expected = {
            "btnInsertEquation": "pencil-plus",
            "btnEditEquation": "edit",
            "btnToggleLatex": "tex",
            "btnBatchConverter": "file-type-docx",
            "btnInsertTikz": "photo-plus",
            "btnEditTikz": "photo-edit",
            "btnToggleTikz": "photo-code",
        }
        with zipfile.ZipFile(ROOT / "addins/powerpoint/EqnTide.ppam") as z:
            names = set(z.namelist())
            ui = ET.fromstring(z.read("customUI/customUI14.xml"))
            rels = ET.fromstring(z.read("customUI/_rels/customUI14.xml.rels"))
            rel_map = {r.attrib["Id"]: r.attrib["Target"] for r in rels}
            ns = {"r": "http://schemas.microsoft.com/office/2009/07/customui"}
            buttons = {btn.attrib["id"]: btn.attrib["image"] for btn in ui.findall(".//r:button", ns)}
            self.assertEqual(set(buttons.keys()), set(expected.keys()))
            self.assertEqual({rel_map[rel_id] for rel_id in buttons.values()},
                             {f"images/{name}.png" for name in expected.values()})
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
            upstream = ROOT / "assets/icons/sources/tabler/LICENSE.txt"
            self.assertEqual((stage / "icons/tabler-LICENSE.txt").read_bytes(), upstream.read_bytes())
            for name in ("README.md", "NOTICE"):
                body = (ROOT / name).read_text(encoding="utf-8")
                for token in ("Tabler Icons", "Paweł Kuna", "MIT License", "assets/icons/sources/tabler/LICENSE.txt"):
                    self.assertIn(token, body)
            self.assertFalse((stage / "icons/sources").exists())
            self.assertFalse((stage / "icons/generated").exists())
            self.assertTrue((stage / "wps-addin/assets/icons/pencil-plus-32.png").is_file())
            self.assertTrue((stage / "word-template/EqnTide.dotm").is_file())


if __name__ == "__main__":
    unittest.main()
