"""Exercise source delivery without network access or a live release."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/packaging"))
import package_native
import source_archive as source


class SourceArchiveTests(unittest.TestCase):
    def test_git_snapshot_excludes_local_state_and_checks_revision_and_inputs(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            repo = root / "checkout"
            repo.mkdir()

            def git(*args):
                return subprocess.check_output(["git", *args], cwd=repo, text=True).strip()

            git("init", "--quiet")
            files = {
                "Cargo.toml": '[package]\nname="fixture"\nversion="1.2.3"\nedition="2021"\n[workspace]\n[workspace.package]\nversion="1.2.3"\n',
                "Cargo.lock": 'version = 4\n[[package]]\nname="fixture"\nversion="1.2.3"\n',
                "src/lib.rs": "",
                ".cargo/config.toml": '[target.x86_64-pc-windows-msvc]\nrustflags = []\n',
                "scripts/install.sh": "echo test",
                "vendor/patch/lib.rs": "",
            }
            for name, content in files.items():
                path = repo / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(content)
            git("add", ".")
            tree = git("write-tree")
            for name in ("scripts/local.py", ".cargo/credentials.toml", "target/binary", ".env"):
                path = repo / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("local")
            folder = root / "extracted"
            folder.mkdir()
            release = "1.2.3-beta.1"
            with patch.object(source, "ROOT", repo), patch.object(source, "INPUTS", tuple(files)), \
                    patch.object(source, "revision", return_value=tree):
                source.snapshot(folder, release)
                for name in ("scripts/local.py", ".cargo/credentials.toml", "target/binary", ".env", ".git"):
                    self.assertFalse((folder / name).exists())
                self.assertIn("rustflags", (folder / ".cargo/config.toml").read_text())
                self.assertIn("EQNTIDE_BUILD_TAG=v1.2.3-beta.1", (folder / "BUILD.md").read_text())
                source.validate_tree(folder, release, tree)
                for label, expected in (("1.2.3", tree), (release, "stale")):
                    with self.assertRaisesRegex(ValueError, "Expected source"):
                        source.validate_tree(folder, label, expected)
                (folder / "Cargo.lock").write_text(
                    '[[package]]\nname="missing"\nversion="1.0.0"\nsource="registry"\n'
                )
                with self.assertRaisesRegex(ValueError, "missing-1.0.0"):
                    source.validate_tree(folder, release, tree)
                (folder / "scripts/install.sh").unlink()
                with self.assertRaisesRegex(ValueError, "scripts/install.sh"):
                    source.validate_tree(folder, release, tree)

    def test_rebuild_checks_the_full_version_from_each_tool(self):
        for app in ("eqntide-cli", "eqntide-desktop", "packager"):
            for suffix in ("", "-beta.1", "-rc.1"):
                release = "1.2.3" + suffix
                source.check_version(app, f"{app} {release}\n", release)
                if suffix:
                    with self.assertRaisesRegex(ValueError, "expected .* got"):
                        source.check_version(app, f"{app} 1.2.3", release)

    def test_channel_checks_use_empty_caches_and_only_stage_the_requested_version(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            folder = root / "extracted"
            folder.mkdir()
            target = "x86_64-pc-windows-msvc"
            relative = Path("target") / target / "release" / "eqntide-cli.exe"
            binary = folder / relative
            binary.parent.mkdir(parents=True)
            labels = []

            def build(tree, label, platform, image, cache):
                self.assertFalse(list(Path(cache).iterdir()))
                Path(cache, "marker").touch()
                self.assertFalse((root / relative).exists())
                labels.append(label)
                binary.write_text(label)
                return [binary]

            release = "1.2.3-beta.1"
            with patch.object(source, "ROOT", root), patch.object(source, "build_and_check", build):
                source.rebuild(folder, release, target, None, check_channels=True)
            self.assertEqual(labels, ["1.2.3", "1.2.3-rc.1", release])
            self.assertEqual((root / relative).read_text(), release)

    def test_packaged_source_directions_follow_the_channel(self):
        for version in ("1.2.3", "1.2.3-beta.1", "1.2.3-rc.1"):
            env = {"GITHUB_RUN_ID": "901", "GITHUB_REPOSITORY": "owner/project"}
            with patch.dict(os.environ, env, clear=True):
                self.assertIn("/owner/project/actions/runs/901", package_native.source_directions(version))
                os.environ["GITHUB_REF"] = "refs/tags/v" + version
                self.assertIn(f"/v{version}/eqntide-{version}-source.tar.xz", package_native.source_directions(version))

    def test_native_jobs_require_the_same_verified_source_as_publication(self):
        workflows = ROOT / ".github/workflows"
        native = (workflows / "build-native.yml").read_text()
        publish = (workflows / "release.yml").read_text()
        self.assertIn("needs: source", native)
        self.assertEqual(native.count("name: eqntide-source"), 2)
        self.assertEqual(native.count("source_archive.py --extract"), 2)
        self.assertNotIn("retention-days:", native)
        self.assertIn("name: eqntide-source", publish)
        self.assertIn("dist/source/*/*.tar.xz", publish)
        self.assertIn("if: startsWith(github.ref, 'refs/tags/')", publish)
        self.assertLess(publish.index("source_archive.py --verify"), publish.index("--write-checksums"))
        self.assertLess(publish.index("--artifacts dist"), publish.index("action-gh-release"))
