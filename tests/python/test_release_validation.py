"""Check that invalid tags and incomplete asset sets cannot reach release publication."""

from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts/packaging"))

import check_release


class ReleaseValidationTests(unittest.TestCase):
    def test_matching_stable_and_prerelease_tags(self):
        for suffix in ("", "-beta.1", "-rc.2", "-preview-1"):
            with self.subTest(suffix=suffix):
                self.assertEqual(check_release.validate_tag(f"v1.5.0{suffix}", "1.5.0"), f"1.5.0{suffix}")

    def test_mismatched_and_malformed_tags(self):
        for tag in ("v1.4.0", "v1.4.0-beta.1", "1.5.0", "v1.5.0-", "v1.5.0-beta..1", "v1.5.0+build", "v1.5.0-01", "v1.5.0-beta.01"):
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                check_release.validate_tag(tag, "1.5.0")

    def test_rejects_missing_and_empty_assets_for_both_channels(self):
        for release in ("1.5.0", "1.5.0-beta.1"):
            with self.subTest(release=release), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                expected = [root / "linux" / release / f"eqntide-{release}-linux-x64.{suffix}" for suffix in ("tar.gz", "deb", "rpm")]
                expected.append(root / "windows" / release / f"eqntide-{release}-windows-x64-setup.exe")
                for path in expected:
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(b"package")
                check_release.validate_assets(root, release)
                for path in expected:
                    path.unlink()
                    with self.assertRaises(ValueError):
                        check_release.validate_assets(root, release)
                    path.touch()
                    with self.assertRaises(ValueError):
                        check_release.validate_assets(root, release)
                    path.write_bytes(b"package")

    def test_tag_validation_uses_full_ref_and_rejects_packaging_override(self):
        version = check_release.package_native.VERSION
        with patch.dict("os.environ", {"GITHUB_REF": f"refs/tags/v{version}", "EQNTIDE_BUILD_TAG": f"v{version}-beta.1"}, clear=True):
            with patch.object(check_release.package_native, "validate_versions"), patch.object(sys, "argv", ["check_release.py"]), self.assertRaises(ValueError):
                check_release.main()

    def test_cli_accepts_matching_tag_contexts(self):
        version = check_release.package_native.VERSION
        for suffix in ("", "-beta.1", "-rc.1"):
            tag = f"v{version}{suffix}"
            with self.subTest(tag=tag), patch.dict("os.environ", {"GITHUB_REF": f"refs/tags/{tag}", "GITHUB_REF_NAME": tag}, clear=True):
                with patch.object(check_release.package_native, "validate_versions"), patch.object(sys, "argv", ["check_release.py"]):
                    check_release.main()

    def test_branch_build_cannot_publish_assets(self):
        with patch.dict("os.environ", {"GITHUB_REF": "refs/heads/main"}, clear=True):
            with patch.object(check_release.package_native, "validate_versions"), patch.object(sys, "argv", ["check_release.py", "--artifacts", "dist"]), self.assertRaises(SystemExit) as error:
                check_release.main()
            self.assertEqual(error.exception.code, 2)


if __name__ == "__main__":
    unittest.main()
