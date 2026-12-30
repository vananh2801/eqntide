"""Verify CI builds, source links and native-only release uploads."""

import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/packaging"))
import build_native
import package_native


class NativeBuildTests(unittest.TestCase):
    def test_rebuild_checks_the_full_version_from_each_tool(self):
        for app in ("eqntide-cli", "eqntide-desktop", "packager"):
            for suffix in ("", "-beta.1", "-rc.1"):
                release = "1.2.3" + suffix
                build_native.check_version(app, f"{app} {release}\n", release)
                if suffix:
                    with self.assertRaisesRegex(ValueError, "expected .* got"):
                        build_native.check_version(app, f"{app} 1.2.3", release)

    def test_channel_checks_build_requested_version_last(self):
        labels = ["1.2.3", "1.2.3-beta.1", "1.2.3-rc.1"]
        for release in labels:
            self.assertEqual(list(build_native.build_labels(release, False)), [release])
            self.assertEqual(list(build_native.build_labels(release, True)),
                             [label for label in labels if label != release] + [release])

    def test_native_builds_verify_the_checkout_and_both_executables(self):
        release = "1.2.3-rc.1"
        for target, platform in package_native.SUPPORTED_TARGETS.items():
            with self.subTest(target=target), patch.object(build_native.subprocess, "run") as run, \
                    patch.object(build_native.subprocess, "check_output") as output:
                output.side_effect = [release, f"eqntide-cli {release}", f"eqntide-desktop {release}"]
                build_native.build_and_check(release, target, "builder:test")
                command = run.call_args.args[0]
                self.assertIn(target, command)
                if platform == "linux":
                    self.assertIn("scripts/packaging/build_linux_portable.py", command)
                    self.assertIn("builder:test", command)
                else:
                    self.assertIn("--locked", command)
                self.assertEqual(output.call_count, 3)
                for call in [run.call_args, *output.call_args_list]:
                    self.assertEqual(call.kwargs["cwd"], ROOT)
                    self.assertEqual(call.kwargs["env"]["EQNTIDE_BUILD_TAG"], "v" + release)

    def test_packaged_source_links_use_commit_for_ci_and_tag_for_releases(self):
        env = {"GITHUB_SHA": "a" * 40, "GITHUB_REPOSITORY": "owner/project", "GITHUB_REF": "refs/heads/main"}
        for version in ("1.2.3", "1.2.3-beta.1", "1.2.3-rc.1"):
            with patch.dict(os.environ, env, clear=True):
                self.assertIn(f"/owner/project/archive/{env['GITHUB_SHA']}.zip", package_native.source_directions(version))
                os.environ["GITHUB_REF"] = "refs/tags/v" + version
                self.assertIn(f"/archive/refs/tags/v{version}.zip", package_native.source_directions(version))

    def test_workflows_only_upload_native_packages_and_checksums(self):
        workflows = ROOT / ".github/workflows"
        native = (workflows / "build-native.yml").read_text()
        publish = (workflows / "release.yml").read_text()
        for workflow in (native, publish):
            self.assertNotIn("eqntide-source", workflow)
            self.assertNotIn("dist/source", workflow)
            self.assertNotIn("source_archive.py", workflow)
            self.assertNotIn(".tar.xz", workflow)
        self.assertEqual(native.count("scripts/packaging/build_native.py"), 2)
        self.assertIn("if: startsWith(github.ref, 'refs/tags/')", publish)
        self.assertLess(publish.index("--artifacts dist"), publish.index("action-gh-release"))
        self.assertEqual(publish.split("files: |")[-1].split(), [
            "dist/*/*/*.tar.gz", "dist/*/*/*.deb", "dist/*/*/*.rpm", "dist/*/*/*.exe", "dist/SHA256SUMS.txt",
        ])
