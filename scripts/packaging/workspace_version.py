"""Read and validate inherited product versions without building or changing Cargo state."""

import json
import os
from pathlib import Path
import re
import subprocess
import tomllib


PRODUCT_PACKAGES = frozenset((
    "eqntide", "eqntide-editor", "eqntide-bridge", "eqntide-cli", "eqntide-desktop",
))
CLEAN_VERSION = re.compile(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)")


def resolve_build_tag(root, env=None, *, explicit_only=False):
    """Resolve the release tag from overrides or an exact tag on the current commit."""
    environment = os.environ if env is None else env
    keys = ("EQNTIDE_BUILD_TAG",) if explicit_only else ("EQNTIDE_BUILD_TAG", "GITHUB_REF_NAME")
    for key in keys:
        value = environment.get(key, "").strip()
        if value:
            return value
    if explicit_only:
        return ""
    try:
        result = subprocess.run(
            ["git", "describe", "--tags", "--exact-match", "HEAD"],
            cwd=root, capture_output=True, text=True, check=False,
        )
    except OSError:
        return ""
    return result.stdout.strip() if result.returncode == 0 else ""


def read_manifest(path):
    """Read one manifest and identify malformed or missing files in errors."""
    try:
        return tomllib.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise RuntimeError(f"Cannot read Cargo manifest {path}: {error}") from error


def workspace_version(root):
    """Resolve the clean base version from the workspace-only root."""
    path = Path(root) / "Cargo.toml"
    manifest = read_manifest(path)
    if "package" in manifest:
        raise RuntimeError(f"Product root {path} must be a workspace-only manifest.")
    version = manifest.get("workspace", {}).get("package", {}).get("version")
    if not isinstance(version, str) or CLEAN_VERSION.fullmatch(version) is None:
        raise RuntimeError(
            f"{path}: [workspace.package].version must be clean X.Y.Z; "
            "keep prerelease suffixes on release tags only."
        )
    return version


def cargo_members(root):
    """Query all workspace members with an offline, locked metadata-only command."""
    root = Path(root).resolve()
    command = [
        "cargo", "metadata", "--no-deps", "--format-version", "1", "--locked",
        "--offline", "--manifest-path", str(root / "Cargo.toml"),
    ]
    try:
        result = subprocess.run(command, cwd=root, capture_output=True, text=True, check=False)
    except OSError as error:
        raise RuntimeError("Cargo is required for source package version validation.") from error
    if result.returncode:
        detail = result.stderr.strip() or result.stdout.strip()
        raise RuntimeError(f"Cannot resolve workspace members without changing Cargo state: {detail}")
    try:
        return json.loads(result.stdout)
    except ValueError as error:
        raise RuntimeError("Cargo returned invalid workspace metadata.") from error


def validate_workspace(root, expected_version, metadata=None):
    """Validate every resolved member, including members outside the default selection."""
    root = Path(root).resolve()
    version = workspace_version(root)
    if expected_version != version:
        raise RuntimeError(
            f"Requested package version {expected_version!r} does not match workspace version {version!r}."
        )
    metadata = cargo_members(root) if metadata is None else metadata
    members = metadata.get("workspace_members")
    if not isinstance(members, list) or not members:
        raise RuntimeError("Cargo metadata must identify all workspace members.")
    packages = {package["id"]: package for package in metadata.get("packages", [])}
    resolved = {}
    for member in members:
        package = packages.get(member)
        if package is None:
            raise RuntimeError(f"Workspace member {member!r} is missing from Cargo package metadata.")
        path = Path(package["manifest_path"])
        if not path.is_absolute():
            path = root / path
        declaration = read_manifest(path).get("package", {}).get("version")
        if declaration != {"workspace": True}:
            raise RuntimeError(f"{path}: declare version.workspace = true instead of a member version override.")
        if package.get("version") != version:
            raise RuntimeError(f"{path}: resolved version {package.get('version')!r} differs from {version!r}.")
        resolved[package["name"]] = package["version"]
    missing = PRODUCT_PACKAGES - resolved.keys()
    if missing:
        raise RuntimeError("Missing product workspace members: " + ", ".join(sorted(missing)))
    return resolved
