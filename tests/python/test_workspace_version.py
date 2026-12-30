"""Exercise virtual-workspace inheritance and complete member validation."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/packaging"))

import workspace_version as versions


def workspace_fixture(root, version="1.6.1"):
    paths = {
        name: (f"apps/{name.removeprefix('eqntide-')}" if name in ("eqntide-cli", "eqntide-desktop") else f"crates/{name}")
        for name in versions.PRODUCT_PACKAGES
    }
    root.joinpath("Cargo.toml").write_text(
        "[workspace]\nmembers = " + json.dumps(sorted(paths.values()))
        + '\ndefault-members = ["apps/cli"]\n[workspace.package]\nversion = '
        + json.dumps(version) + "\n", encoding="utf-8",
    )
    metadata = {"workspace_members": [], "packages": []}
    for name, relative in sorted(paths.items()):
        manifest = root / relative / "Cargo.toml"
        manifest.parent.mkdir(parents=True)
        manifest.write_text(f'[package]\nname = "{name}"\nversion.workspace = true\n', encoding="utf-8")
        identity = f"{name}@{version}"
        metadata["workspace_members"].append(identity)
        metadata["packages"].append({"id": identity, "name": name, "version": version, "manifest_path": str(manifest)})
    return metadata


class WorkspaceVersionTests(unittest.TestCase):
    def test_archive_without_git_uses_full_explicit_release_tag(self):
        import package_native
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            with patch.dict("os.environ", {}, clear=True):
                self.assertEqual(package_native.resolve_release_version("1.8.0", root=root), "1.8.0")
            for suffix in ("", "-beta.1", "-rc.2"):
                label = "1.8.0" + suffix
                with patch.dict("os.environ", {"EQNTIDE_BUILD_TAG": "v" + label}, clear=True):
                    self.assertEqual(package_native.resolve_release_version("1.8.0", root=root), label)

    def test_resolve_build_tag_uses_environment_then_exact_head(self):
        with patch.object(versions.subprocess, "run") as run:
            environment = {"EQNTIDE_BUILD_TAG": " v1.6.1-beta.1 ", "GITHUB_REF_NAME": "v1.6.0"}
            self.assertEqual(versions.resolve_build_tag(ROOT, environment), "v1.6.1-beta.1")
            environment["EQNTIDE_BUILD_TAG"] = " "
            self.assertEqual(versions.resolve_build_tag(ROOT, environment), "v1.6.0")
            self.assertEqual(versions.resolve_build_tag(ROOT, environment, explicit_only=True), "")
            run.assert_not_called()
            run.return_value = subprocess.CompletedProcess([], 0, stdout="v1.6.1\n")
            self.assertEqual(versions.resolve_build_tag(ROOT, {}), "v1.6.1")
            run.assert_called_once_with(
                ["git", "describe", "--tags", "--exact-match", "HEAD"],
                cwd=ROOT, capture_output=True, text=True, check=False,
            )

    def test_all_members_are_checked_with_only_cli_in_the_default_selection(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            metadata = workspace_fixture(root)
            resolved = versions.validate_workspace(root, "1.6.1", metadata)
            self.assertEqual(set(resolved), versions.PRODUCT_PACKAGES)
            self.assertEqual(set(resolved.values()), {"1.6.1"})

    def test_added_member_cannot_bypass_inheritance_validation(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            metadata = workspace_fixture(root)
            manifest = root / "crates/extra/Cargo.toml"
            manifest.parent.mkdir(parents=True)
            manifest.write_text('[package]\nname = "extra"\nversion.workspace = true\n', encoding="utf-8")
            root_manifest = root / "Cargo.toml"
            root_manifest.write_text(root_manifest.read_text().replace("members = [", 'members = ["crates/extra", ', 1))
            metadata["workspace_members"].append("extra")
            metadata["packages"].append({"id": "extra", "name": "extra", "version": "1.6.1", "manifest_path": str(manifest)})
            self.assertIn("extra", versions.validate_workspace(root, "1.6.1", metadata))
            manifest.write_text('[package]\nname = "extra"\nversion = "1.6.1"\n', encoding="utf-8")
            with self.assertRaisesRegex(RuntimeError, "extra.*version.workspace"):
                versions.validate_workspace(root, "1.6.1", metadata)

    def test_explicit_matching_drifted_and_missing_member_versions_are_rejected(self):
        for declaration in ('version = "1.6.1"', 'version = "1.5.0"', "version.workspace = false", ""):
            with self.subTest(declaration=declaration), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                metadata = workspace_fixture(root)
                manifest = Path(metadata["packages"][0]["manifest_path"])
                manifest.write_text('[package]\nname = "example"\n' + declaration + "\n", encoding="utf-8")
                with self.assertRaisesRegex(RuntimeError, "version.workspace = true"):
                    versions.validate_workspace(root, "1.6.1", metadata)

    def test_invalid_or_missing_base_version_fails_before_metadata_lookup(self):
        for version in ("1.6.1-beta.1", "1.6.1+build", "01.6.1", "invalid", None):
            with self.subTest(version=version), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                root.joinpath("Cargo.toml").write_text("[workspace.package]\n" + (f'version = "{version}"\n' if version else ""))
                with patch.object(versions, "cargo_members") as metadata:
                    with self.assertRaisesRegex(RuntimeError, "clean X.Y.Z"):
                        versions.validate_workspace(root, "1.6.1")
                    metadata.assert_not_called()

    def test_missing_or_malformed_member_manifest_is_identified(self):
        for content in (None, "[package"):
            with self.subTest(content=content), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                metadata = workspace_fixture(root)
                manifest = Path(metadata["packages"][0]["manifest_path"])
                if content is None:
                    manifest.unlink()
                else:
                    manifest.write_text(content)
                with self.assertRaisesRegex(RuntimeError, "Cannot read Cargo manifest") as failure:
                    versions.validate_workspace(root, "1.6.1", metadata)
                self.assertIn(str(manifest), str(failure.exception))

    def test_missing_product_member_and_missing_metadata_record_fail(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            metadata = workspace_fixture(root)
            missing = metadata["workspace_members"].pop()
            with self.assertRaisesRegex(RuntimeError, "Missing product workspace members"):
                versions.validate_workspace(root, "1.6.1", metadata)
            metadata["workspace_members"].append(missing)
            metadata["packages"] = [package for package in metadata["packages"] if package["id"] != missing]
            with self.assertRaisesRegex(RuntimeError, "missing from Cargo package metadata"):
                versions.validate_workspace(root, "1.6.1", metadata)

    def test_resolved_or_requested_version_drift_fails(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            metadata = workspace_fixture(root)
            with self.assertRaisesRegex(RuntimeError, "Requested package version"):
                versions.validate_workspace(root, "1.5.0", metadata)
            metadata["packages"][0]["version"] = "1.5.0"
            with self.assertRaisesRegex(RuntimeError, "resolved version"):
                versions.validate_workspace(root, "1.6.1", metadata)

    def test_metadata_query_is_locked_offline_and_does_not_build(self):
        response = subprocess.CompletedProcess([], 0, stdout='{"workspace_members": [], "packages": []}', stderr="")
        with patch.object(versions.subprocess, "run", return_value=response) as run:
            versions.cargo_members(ROOT)
        command = run.call_args.args[0]
        self.assertEqual(command[:2], ["cargo", "metadata"])
        for flag in ("--no-deps", "--locked", "--offline", "--manifest-path"):
            self.assertIn(flag, command)
        self.assertNotIn("build", command)

    def test_metadata_failures_are_actionable(self):
        with patch.object(versions.subprocess, "run", side_effect=FileNotFoundError):
            with self.assertRaisesRegex(RuntimeError, "Cargo is required"):
                versions.cargo_members(ROOT)
        response = subprocess.CompletedProcess([], 101, stdout="", stderr="missing member manifest")
        with patch.object(versions.subprocess, "run", return_value=response):
            with self.assertRaisesRegex(RuntimeError, "missing member manifest"):
                versions.cargo_members(ROOT)
        response = subprocess.CompletedProcess([], 0, stdout="not-json", stderr="")
        with patch.object(versions.subprocess, "run", return_value=response):
            with self.assertRaisesRegex(RuntimeError, "invalid workspace metadata"):
                versions.cargo_members(ROOT)

    def test_real_product_workspace_inherits_one_version(self):
        version = versions.workspace_version(ROOT)
        resolved = versions.validate_workspace(ROOT, version)
        self.assertEqual(set(resolved), versions.PRODUCT_PACKAGES)
        self.assertEqual(set(resolved.values()), {version})


if __name__ == "__main__":
    unittest.main()
