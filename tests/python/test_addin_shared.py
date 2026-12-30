"""Verify shared add-in drift detection and host-block preservation."""

from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[2]
SYNC = ROOT / "scripts/sync_addin_shared.py"


class SharedAddinTests(unittest.TestCase):
    def test_addin_grant_and_third_party_licenses(self):
        grant = (ROOT / "addins/LICENSE").read_text(encoding="utf-8")
        self.assertIn("SPDX-License-Identifier: GPL-3.0-or-later", grant)
        self.assertIn("through v1.18.0", grant)
        previous = (ROOT / "addins/LICENSE-MIT").read_text(encoding="utf-8")
        self.assertTrue(previous.startswith("MIT License"))
        self.assertIn("Copyright (c) 2026 Anh and contributors", previous)
        helper = (ROOT / "addins/shared/excel_press.py").read_text(encoding="utf-8")
        self.assertIn("Copyright (c) 2015, Brandan [coldfusion]", helper)
        self.assertIn("Permission is hereby granted", helper)
        self.assertNotIn("GPL-3.0-or-later", helper)

    def test_all_distributed_addins_contain_gpl_and_separate_mit_notices(self):
        for source in ("word/EqnTide.dotm", "powerpoint/EqnTide.ppam"):
            with zipfile.ZipFile(ROOT / "addins" / source) as template:
                notices = template.read("LICENSE.txt")
                self.assertTrue(notices.startswith((ROOT / "addins/LICENSE").read_bytes()))
                for name in ("LICENSE", "addins/LICENSE-MIT", "assets/icons/sources/tabler/LICENSE.txt"):
                    self.assertEqual(notices.count((ROOT / name).read_bytes()), 1, name)
                self.assertIn(b'Target="LICENSE.txt"', template.read("_rels/.rels"))
                for host in ("wps-docs", "wps-slides"):
                    self.assertEqual((ROOT / "addins" / host / "LICENSE.txt").read_bytes(), notices)

    def test_check_and_sync_repair_drift_without_changing_host_code(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            for directory in ("shared", "wps-docs", "wps-slides"):
                shutil.copytree(
                    ROOT / "addins" / directory, root / "addins" / directory,
                    ignore=shutil.ignore_patterns("__pycache__"),
                )
            for host in ("word", "powerpoint"):
                module = root / "addins" / host / "EqnTide.bas"
                module.parent.mkdir()
                shutil.copyfile(ROOT / "addins" / host / "EqnTide.bas", module)

            for name in ("LICENSE", "addins/LICENSE", "addins/LICENSE-MIT", "assets/icons/sources/tabler/LICENSE.txt"):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / name, root / name)
            command = [sys.executable, str(SYNC), "--root", str(root)]
            checked = subprocess.run([*command, "--check"], check=False, capture_output=True)
            self.assertEqual(checked.returncode, 0, checked.stderr)

            vba = root / "addins/word/EqnTide.bas"
            vba_source = vba.read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
            vba_source += b"' Host-specific change\r\n"
            stale_vba = vba_source.replace(b"Private Function JsonEscape(", b"Private Function StaleEscape(")
            vba.write_bytes(stale_vba)

            bridge = root / "addins/wps-docs/scripts/bridge.js"
            bridge_source = bridge.read_bytes() + b"\n// Writer-specific change\n"
            stale_bridge = bridge_source.replace(b"function getBridgeToken(", b"function staleToken(")
            bridge.write_bytes(stale_bridge)

            icon = root / "addins/wps-slides/assets/icons/edit-32.png"
            icon.unlink()
            checked = subprocess.run([*command, "--check"], check=False, capture_output=True)
            self.assertEqual(checked.returncode, 1)
            for path in (vba, bridge, icon):
                self.assertIn(path.name.encode(), checked.stderr)
            self.assertEqual(vba.read_bytes(), stale_vba)
            self.assertEqual(bridge.read_bytes(), stale_bridge)
            self.assertFalse(icon.exists())

            result = subprocess.run(command, check=False, capture_output=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(vba.read_bytes(), vba_source)
            self.assertEqual(bridge.read_bytes(), bridge_source)
            self.assertEqual(icon.read_bytes(), (ROOT / "addins/shared/wps/assets/icons/edit-32.png").read_bytes())
            checked = subprocess.run([*command, "--check"], check=False, capture_output=True)
            self.assertEqual(checked.returncode, 0, checked.stderr)
