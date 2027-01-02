"""Unit tests for build artifact cleanup (`scripts/packaging/clean_build.py`)."""

from __future__ import annotations

from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "packaging"))
import clean_build  # noqa: E402


class CleanBuildTests(unittest.TestCase):
    """Verify default workspace-only cleanup and opt-in pruning flags."""

    def test_default_plan_runs_workspace_clean_only(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "target" / "x86_64-unknown-linux-gnu").mkdir(parents=True)
            (root / "target" / "test_exports").mkdir(parents=True)
            (root / "dist" / "linux" / "1.17.0").mkdir(parents=True)
            (root / "dist" / "linux" / "1.18.0").mkdir(parents=True)

            plan = clean_build.build_clean_plan(root=root, dry_run=True)
            self.assertEqual(plan.cargo_commands, (("cargo", "clean", "--workspace", "--dry-run"),))
            self.assertEqual(plan.remove_dirs, ())

    def test_opt_in_flags_select_cross_doc_exports_and_stale_dist(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            linux_cross = root / "target" / "x86_64-unknown-linux-gnu"
            win_cross = root / "target" / "x86_64-pc-windows-msvc"
            exports = root / "target" / "test_exports"
            for directory in (linux_cross, win_cross, exports):
                directory.mkdir(parents=True)

            for version in ("1.17.4", "1.18.0-beta.1", "1.18.0"):
                (root / "dist" / "linux" / version).mkdir(parents=True)
            for version in ("1.16.0", "1.18.0"):
                (root / "dist" / "windows" / version).mkdir(parents=True)

            plan = clean_build.build_clean_plan(
                root=root,
                include_cross=True,
                include_doc=True,
                include_exports=True,
                dist_keep=1,
                dry_run=False,
            )
            self.assertEqual(
                plan.cargo_commands,
                (
                    ("cargo", "clean", "--workspace"),
                    ("cargo", "clean", "--doc"),
                ),
            )
            self.assertIn(linux_cross, plan.remove_dirs)
            self.assertIn(win_cross, plan.remove_dirs)
            self.assertIn(exports, plan.remove_dirs)
            # 1.18.0 is kept for both platforms; 1.18.0-beta.1, 1.17.4, and 1.16.0 are pruned.
            self.assertIn(root / "dist" / "linux" / "1.18.0-beta.1", plan.remove_dirs)
            self.assertIn(root / "dist" / "linux" / "1.17.4", plan.remove_dirs)
            self.assertIn(root / "dist" / "windows" / "1.16.0", plan.remove_dirs)
            self.assertNotIn(root / "dist" / "linux" / "1.18.0", plan.remove_dirs)
            self.assertNotIn(root / "dist" / "windows" / "1.18.0", plan.remove_dirs)

    def test_version_sort_orders_stable_above_prerelease(self) -> None:
        versions = ["1.18.0-beta.2", "1.18.0", "1.18.0-beta.10", "1.17.9", "1.18.0-rc.1"]
        ordered = sorted(versions, key=clean_build.version_sort_key, reverse=True)
        self.assertEqual(
            ordered,
            ["1.18.0", "1.18.0-rc.1", "1.18.0-beta.10", "1.18.0-beta.2", "1.17.9"],
        )


if __name__ == "__main__":
    unittest.main()
