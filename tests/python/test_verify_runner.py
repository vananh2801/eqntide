"""Unit tests for the diff-aware verification runner (`scripts/checks/verify.py`)."""

from __future__ import annotations

from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "checks"))
import verify  # noqa: E402


class VerifyRunnerPlanningTests(unittest.TestCase):
    """Verify crate fan-out, subsystem triggers, and full-mode planning."""

    def test_desktop_only_diff_scopes_rust_checks_to_desktop_crate(self) -> None:
        steps = verify.plan_checks(
            ["apps/desktop/src/app/batch/footer.rs"],
            mode="fast",
            python_exe="python3",
        )
        commands = [step.command for step in steps]
        self.assertEqual(
            commands,
            [
                ("cargo", "fmt", "--all", "--check"),
                ("cargo", "clippy", "-p", "eqntide-desktop", "--all-targets", "--locked", "--", "-D", "warnings"),
                ("cargo", "test", "-p", "eqntide-desktop", "--all-targets", "--locked"),
            ],
        )

    def test_editor_diff_fans_out_to_editor_and_desktop(self) -> None:
        affected = verify.resolve_affected_crates(["crates/eqntide-editor/src/lib.rs"])
        self.assertEqual(affected, ["eqntide-editor", "eqntide-desktop"])

    def test_bridge_diff_fans_out_to_bridge_cli_and_desktop(self) -> None:
        affected = verify.resolve_affected_crates(["crates/eqntide-bridge/src/compute.rs"])
        self.assertEqual(affected, ["eqntide-bridge", "eqntide-cli", "eqntide-desktop"])

    def test_engine_diff_fans_out_to_full_workspace(self) -> None:
        steps = verify.plan_checks(
            ["crates/eqntide/src/latex/mod.rs"],
            mode="fast",
            python_exe="python3",
        )
        commands = [step.command for step in steps]
        self.assertIn(
            ("cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"),
            commands,
        )
        self.assertIn(("cargo", "test", "--workspace", "--all-targets", "--locked"), commands)
        self.assertFalse(any("doc" in cmd for cmd in commands))

    def test_fast_mode_triggers_doc_only_when_requested(self) -> None:
        steps = verify.plan_checks(
            ["apps/cli/src/main.rs"],
            mode="fast",
            include_doc=True,
            python_exe="python3",
        )
        doc_steps = [step for step in steps if step.command[:2] == ("cargo", "doc")]
        self.assertEqual(len(doc_steps), 1)
        self.assertEqual(doc_steps[0].env_overrides, {"RUSTDOCFLAGS": "-D warnings"})

    def test_non_rust_subsystem_triggers(self) -> None:
        steps = verify.plan_checks(
            [
                "locales/ru/palette.json",
                "addins/shared/eqntide_notice.js",
                "addins/wps-docs/main.js",
                "assets/icons/eqntide.svg",
                "scripts/checks/verify.py",
                "deny.toml",
            ],
            mode="fast",
            python_exe="python3",
            has_cargo_deny=True,
            has_wps_node_modules=False,
        )
        commands = [step.command for step in steps]
        self.assertIn(("python3", "scripts/checks/check_workspace.py"), commands)
        self.assertIn(("python3", "scripts/packaging/check_release.py"), commands)
        self.assertIn(("python3", "scripts/sync_addin_locales.py", "--check"), commands)
        self.assertIn(("python3", "scripts/sync_addin_shared.py", "--check"), commands)
        self.assertIn(("python3", "scripts/assets/render_icons.py", "--check"), commands)
        self.assertIn(("python3", "scripts/assets/generate_palette_icons.py", "--check"), commands)
        self.assertIn(("python3", "-m", "py_compile", "scripts/checks/verify.py"), commands)
        self.assertIn(
            ("python3", "-m", "unittest", "discover", "-s", "tests/python", "-p", "test_*.py"),
            commands,
        )
        self.assertIn(("node", "scripts/checks/check_addin_scripts.js"), commands)
        self.assertIn(("npm", "ci", "--prefix", "tests/wps"), commands)
        self.assertIn(("npm", "test", "--prefix", "tests/wps"), commands)
        self.assertTrue(any(cmd[:2] == ("cargo", "deny") for cmd in commands))

    def test_docs_only_diff_schedules_zero_checks(self) -> None:
        steps = verify.plan_checks(["docs/EXTENSION_MAP.md"], mode="fast", python_exe="python3")
        self.assertEqual(steps, [])

    def test_full_mode_mirrors_ci_gates(self) -> None:
        steps = verify.plan_checks(
            [],
            mode="full",
            python_exe="python3",
            has_cargo_deny=True,
            has_wps_node_modules=True,
        )
        commands = [step.command for step in steps]
        self.assertIn(("cargo", "fmt", "--all", "--check"), commands)
        self.assertIn(
            ("cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"),
            commands,
        )
        self.assertIn(("cargo", "test", "--workspace", "--all-targets", "--locked"), commands)
        self.assertIn(("cargo", "doc", "--workspace", "--no-deps", "--locked"), commands)
        self.assertIn(("python3", "scripts/checks/check_workspace.py"), commands)
        self.assertIn(("python3", "scripts/packaging/check_release.py"), commands)
        self.assertIn(("python3", "scripts/sync_addin_locales.py", "--check"), commands)
        self.assertIn(("python3", "scripts/sync_addin_shared.py", "--check"), commands)
        self.assertIn(("python3", "scripts/assets/render_icons.py", "--check"), commands)
        self.assertIn(("python3", "scripts/assets/generate_palette_icons.py", "--check"), commands)
        self.assertIn(("node", "scripts/checks/check_addin_scripts.js"), commands)
        self.assertIn(("npm", "test", "--prefix", "tests/wps"), commands)
        self.assertFalse(any(cmd[:2] == ("npm", "ci") for cmd in commands))
        self.assertTrue(any(cmd[:2] == ("cargo", "deny") for cmd in commands))


if __name__ == "__main__":
    unittest.main()
