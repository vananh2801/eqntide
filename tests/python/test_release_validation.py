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
                expected.append(root / "source" / release / f"eqntide-{release}-source.tar.xz")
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
        with tempfile.TemporaryDirectory() as temporary:
            changelog = Path(temporary) / "CHANGELOG.md"
            changelog.write_text(
                f"# Changelog\n\n"
                f"## [{version}-rc.1] - 2026-12-26\n\n### Fixed\n- RC fix.\n\n"
                f"## [{version}-beta.1] - 2026-12-25\n\n### Added\n- Beta feature.\n\n"
                f"## [{version}] - 2026-12-24\n\n### Added\n- Stable release.\n",
                encoding="utf-8",
            )
            for suffix in ("", "-beta.1", "-rc.1"):
                tag = f"v{version}{suffix}"
                with self.subTest(tag=tag), patch.dict("os.environ", {"GITHUB_REF": f"refs/tags/{tag}", "GITHUB_REF_NAME": tag}, clear=True):
                    with patch.object(check_release.package_native, "validate_versions"), patch.object(
                        sys, "argv", ["check_release.py", "--changelog", str(changelog)]
                    ):
                        check_release.main()

    def test_branch_build_cannot_publish_assets(self):
        with patch.dict("os.environ", {"GITHUB_REF": "refs/heads/main"}, clear=True):
            with patch.object(check_release.package_native, "validate_versions"), patch.object(sys, "argv", ["check_release.py", "--artifacts", "dist"]), self.assertRaises(SystemExit) as error:
                check_release.main()
            self.assertEqual(error.exception.code, 2)

    def test_write_and_validate_checksums_manifest_for_both_channels(self):
        import hashlib

        release_workflow = (Path(__file__).resolve().parents[2] / ".github/workflows/release.yml").read_text(encoding="utf-8")
        self.assertIn(
            "check_release.py --write-checksums dist --artifacts dist --write-release-notes dist/RELEASE_NOTES.md",
            release_workflow,
        )
        self.assertIn("body_path: dist/RELEASE_NOTES.md", release_workflow)
        self.assertIn("dist/SHA256SUMS.txt", release_workflow)

        for release in ("1.10.0", "1.10.0-beta.1"):
            with self.subTest(release=release), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                assets = check_release.expected_assets(root, release)
                self.assertEqual(len(assets), 5)
                for idx, path in enumerate(assets):
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(f"payload-{release}-{idx}".encode())
                manifest = check_release.write_checksums(root, release)
                self.assertEqual(manifest, root / "SHA256SUMS.txt")
                lines = manifest.read_text(encoding="utf-8").splitlines()
                self.assertEqual(len(lines), 5)
                for line, path in zip(lines, assets):
                    expected_digest = hashlib.sha256(path.read_bytes()).hexdigest()
                    self.assertEqual(line, f"{expected_digest}  {path.name}")
                check_release.validate_checksums(root, release)
                source = root / "source" / release / f"eqntide-{release}-source.tar.xz"
                self.assertIn(source, assets)
                original = source.read_bytes()
                source.write_bytes(b"tampered")
                with self.assertRaisesRegex(ValueError, "source.tar.xz"):
                    check_release.validate_checksums(root, release)
                source.write_bytes(original)
                complete = manifest.read_bytes()
                manifest.write_text("\n".join(line for line in lines if source.name not in line))
                with self.assertRaisesRegex(ValueError, "source.tar.xz"):
                    check_release.validate_checksums(root, release)
                manifest.write_bytes(complete)
                installer = next(path for path in assets if path.suffix == ".exe")
                installer.write_bytes(b"tampered")
                with self.assertRaises(ValueError):
                    check_release.validate_checksums(root, release)

    def test_validate_checksums_rejects_missing_malformed_incomplete_and_mismatched(self):
        version = check_release.package_native.VERSION
        tag = f"v{version}"
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            changelog = root / "CHANGELOG.md"
            changelog.write_text(f"# Changelog\n\n## [{version}] - 2026-12-26\n\n### Added\n- Release entry.\n", encoding="utf-8")
            assets = check_release.expected_assets(root, version)
            for idx, path in enumerate(assets):
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(f"asset-{idx}".encode())

            # 1. Missing SHA256SUMS.txt fails validation and CLI --artifacts gate.
            with self.assertRaises(ValueError):
                check_release.validate_checksums(root, version)
            with patch.dict("os.environ", {"GITHUB_REF": f"refs/tags/{tag}", "GITHUB_REF_NAME": tag}, clear=True):
                with patch.object(check_release.package_native, "validate_versions"), patch.object(
                    sys, "argv", ["check_release.py", "--artifacts", str(root), "--changelog", str(changelog)]
                ), self.assertRaises(ValueError):
                    check_release.main()

            # 2. CLI --write-checksums --artifacts generates and validates cleanly.
            with patch.dict("os.environ", {"GITHUB_REF": f"refs/tags/{tag}", "GITHUB_REF_NAME": tag}, clear=True):
                with patch.object(check_release.package_native, "validate_versions"), patch.object(
                    sys, "argv", ["check_release.py", "--write-checksums", str(root), "--artifacts", str(root), "--changelog", str(changelog)]
                ):
                    check_release.main()

            manifest = root / "SHA256SUMS.txt"
            valid_text = manifest.read_text(encoding="utf-8")
            valid_lines = valid_text.splitlines()

            # 3. Empty manifest fails.
            manifest.write_text("", encoding="utf-8")
            with self.assertRaises(ValueError):
                check_release.validate_checksums(root, version)

            # 4. Malformed line fails.
            manifest.write_text("not-a-sha256  bad.deb\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                check_release.validate_checksums(root, version)

            # 5. Incomplete manifest (missing one asset) fails.
            manifest.write_text("\n".join(valid_lines[:-1]) + "\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                check_release.validate_checksums(root, version)

            # 6. Duplicate entry fails.
            manifest.write_text("\n".join(valid_lines + [valid_lines[0]]) + "\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                check_release.validate_checksums(root, version)

            # 7. Extra unexpected asset fails.
            manifest.write_text(valid_text + ("0" * 64) + "  unexpected.zip\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                check_release.validate_checksums(root, version)

            # 8. Tampered digest mismatch fails.
            tampered_first = ("f" * 64) + valid_lines[0][64:]
            manifest.write_text("\n".join([tampered_first] + valid_lines[1:]) + "\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                check_release.validate_checksums(root, version)

    def test_extract_release_notes_stable_and_prerelease_sections(self):
        sample = (
            "# Changelog\n\n"
            "## [1.15.0] - 2026-12-26\n\n"
            "### Added\n"
            "- Stable item 1\n\n"
            "### Fixed\n"
            "- Stable fix\n\n\n"
            "## [1.15.0-beta.1] - 2026-12-26\n\n"
            "### Changed\n"
            "- Beta item\n\n"
            "## [v1.14.5]\n\n"
            "### Fixed\n"
            "- Old patch\n"
        )
        with tempfile.TemporaryDirectory() as temporary:
            changelog = Path(temporary) / "CHANGELOG.md"
            changelog.write_text(sample, encoding="utf-8")

            stable = check_release.extract_release_notes(changelog, "1.15.0")
            self.assertEqual(
                stable,
                "### Added\n- Stable item 1\n\n### Fixed\n- Stable fix\n",
            )

            beta = check_release.extract_release_notes(changelog, "1.15.0-beta.1")
            self.assertEqual(beta, "### Changed\n- Beta item\n")

            old = check_release.extract_release_notes(changelog, "1.14.5")
            self.assertEqual(old, "### Fixed\n- Old patch\n")

    def test_repeated_rc_notes_keep_changelog_and_link_once(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            changelog = root / "CHANGELOG.md"
            original = "## [1.8.0-rc.1]\n- Candidate\n## [1.8.0]\n- Stable\n"
            changelog.write_text(original)
            output = root / "rendered.md"
            for _ in range(2):
                check_release.write_release_notes(output, changelog, "1.8.0-rc.1")
                self.assertEqual(output.read_text(), "- Candidate\n\n[Corresponding Source for 1.8.0-rc.1]"
                                 "(https://github.com/vananh2801/eqntide/releases/download/"
                                 "v1.8.0-rc.1/eqntide-1.8.0-rc.1-source.tar.xz)\n")
                self.assertEqual(changelog.read_text(), original)

    def test_extract_release_notes_rejects_missing_and_empty_sections(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            missing_file = root / "MISSING.md"
            with self.assertRaises(ValueError):
                check_release.extract_release_notes(missing_file, "1.15.0")

            changelog = root / "CHANGELOG.md"
            changelog.write_text(
                "# Changelog\n\n"
                "## [1.15.0] - 2026-12-26\n\n\n"
                "## [1.14.5] - 2026-12-20\n\n"
                "- Previous release\n",
                encoding="utf-8",
            )
            with self.assertRaises(ValueError):
                check_release.extract_release_notes(changelog, "1.15.0")
            with self.assertRaises(ValueError):
                check_release.extract_release_notes(changelog, "1.15.0-beta.1")

    def test_cli_write_release_notes_creates_parent_dirs_and_validates_tags(self):
        version = check_release.package_native.VERSION
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            changelog = root / "CHANGELOG.md"
            changelog.write_text(
                f"# Changelog\n\n"
                f"## [{version}-beta.1] - 2026-12-26\n\n"
                f"### Added\n"
                f"- Beta notes\n\n"
                f"## [{version}] - 2026-12-26\n\n"
                f"### Added\n"
                f"- Stable notes\n",
                encoding="utf-8",
            )
            out_file = root / "nested" / "dist" / "RELEASE_NOTES.md"
            with patch.dict("os.environ", {"EQNTIDE_BUILD_TAG": f"v{version}-beta.1"}, clear=True):
                with patch.object(check_release.package_native, "validate_versions"), patch.object(
                    sys,
                    "argv",
                    [
                        "check_release.py",
                        "--changelog",
                        str(changelog),
                        "--write-release-notes",
                        str(out_file),
                    ],
                ):
                    check_release.main()
            label = version + "-beta.1"
            expected = (f"### Added\n- Beta notes\n\n[Corresponding Source for {label}]"
                        f"(https://github.com/vananh2801/eqntide/releases/download/v{label}/eqntide-{label}-source.tar.xz)\n")
            self.assertEqual(out_file.read_text(encoding="utf-8"), expected)

            with patch.dict("os.environ", {"EQNTIDE_BUILD_TAG": f"v{version}-rc.1"}, clear=True):
                with patch.object(check_release.package_native, "validate_versions"), patch.object(
                    sys,
                    "argv",
                    [
                        "check_release.py",
                        "--changelog",
                        str(changelog),
                        "--write-release-notes",
                        str(out_file),
                    ],
                ), self.assertRaises(ValueError):
                    check_release.main()

            with patch.dict("os.environ", {}, clear=True):
                with patch.object(check_release.package_native, "validate_versions"), patch.object(
                    sys,
                    "argv",
                    [
                        "check_release.py",
                        "--tag",
                        f"v{version}",
                        "--changelog",
                        str(changelog),
                        "--write-release-notes",
                        str(out_file),
                    ],
                ):
                    check_release.main()
            label = version + ""
            expected = (f"### Added\n- Stable notes\n\n[Corresponding Source for {label}]"
                        f"(https://github.com/vananh2801/eqntide/releases/download/v{label}/eqntide-{label}-source.tar.xz)\n")
            self.assertEqual(out_file.read_text(encoding="utf-8"), expected)


if __name__ == "__main__":
    unittest.main()
