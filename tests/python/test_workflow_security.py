"""Supply-chain security checks for GitHub Actions workflows."""

from __future__ import annotations

import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
WORKFLOWS_DIR = ROOT / ".github" / "workflows"

USES_LINE_RE = re.compile(r"^\s*(?:-\s*)?uses:\s*([^\s#]+)")
PINNED_ACTION_RE = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_./-]+)?@[0-9a-f]{40}$")
INLINE_SHA256_RE = re.compile(r'echo\s+"[0-9a-f]{64}\s+\$archive"\s*\|\s*sha256sum\s+--check')
PINNED_NSIS_RE = re.compile(r"choco\s+install\s+nsis\s+.*--version=[0-9]+(?:\.[0-9]+)+")


class WorkflowSecurityTests(unittest.TestCase):
    """Verify workflow action pinning, inline tool checksums, and pinned package versions."""

    def test_all_external_uses_are_pinned_to_40_char_commit_shas(self) -> None:
        workflow_files = sorted(WORKFLOWS_DIR.glob("*.yml"))
        expected = {"ci.yml", "build-native.yml", "release.yml"}
        self.assertTrue(
            expected.issubset({path.name for path in workflow_files}),
            f"missing expected workflows in {WORKFLOWS_DIR}",
        )

        external_count = 0
        for workflow in workflow_files:
            lines = workflow.read_text(encoding="utf-8").splitlines()
            for line_num, line in enumerate(lines, start=1):
                match = USES_LINE_RE.match(line)
                if not match:
                    continue
                target = match.group(1).strip("'\"")
                if target.startswith("./"):
                    continue
                external_count += 1
                self.assertRegex(
                    target,
                    PINNED_ACTION_RE,
                    f"{workflow.name}:{line_num} must pin external action to a 40-char lowercase hex SHA: {target}",
                )

        self.assertGreaterEqual(external_count, 10)

    def test_actionlint_verifies_inline_sha256_without_remote_checksums_file(self) -> None:
        ci_text = (WORKFLOWS_DIR / "ci.yml").read_text(encoding="utf-8")
        self.assertNotIn("checksums.txt", ci_text)
        self.assertRegex(
            ci_text,
            INLINE_SHA256_RE,
            "ci.yml must verify actionlint archive against an inline committed SHA-256 digest",
        )

    def test_nsis_fallback_install_pins_explicit_version(self) -> None:
        build_text = (WORKFLOWS_DIR / "build-native.yml").read_text(encoding="utf-8")
        self.assertRegex(
            build_text,
            PINNED_NSIS_RE,
            "build-native.yml must pass an explicit --version to choco install nsis",
        )


if __name__ == "__main__":
    unittest.main()
