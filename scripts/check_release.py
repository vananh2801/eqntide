#!/usr/bin/env python3
"""Validate workspace/tag versions and the complete native release asset set."""

import argparse
import os
from pathlib import Path
import re

import package_native


def validate_tag(tag, version):
    """Return the release label only for a matching stable or SemVer prerelease tag."""
    match = re.fullmatch(r"v(\d+\.\d+\.\d+)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?", tag)
    if match is None or match[1] != version:
        raise ValueError(f"Release tag {tag!r} must match v{version} or v{version}-<prerelease>.")
    identifiers = version.split(".") + (match[2].split(".") if match[2] else [])
    if any(part.isdigit() and len(part) > 1 and part.startswith("0") for part in identifiers):
        raise ValueError(f"Release tag {tag!r} has a numeric identifier with a leading zero.")
    return tag[1:]


def validate_assets(root, release):
    """Require each expected Windows/Linux release file to exist and contain data."""
    linux = root / "linux" / release
    windows = root / "windows" / release
    expected = [linux / f"eqntide-{release}-linux-x64.{suffix}" for suffix in ("tar.gz", "deb", "rpm")]
    expected.append(windows / f"eqntide-{release}-windows-x64-setup.exe")
    missing = [str(path) for path in expected if not path.is_file() or path.stat().st_size == 0]
    if missing:
        raise ValueError("Missing or empty release assets: " + ", ".join(missing))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--artifacts", type=Path, help="Validate downloaded release assets under this directory")
    args = parser.parse_args()
    package_native.validate_versions(package_native.VERSION)
    ref = os.environ.get("GITHUB_REF", "")
    if ref.startswith("refs/tags/"):
        tag = ref.removeprefix("refs/tags/")
        release = validate_tag(tag, package_native.VERSION)
        resolved = package_native.resolve_release_version()
        if resolved != release:
            raise ValueError(f"Packaging label {resolved!r} does not match tag label {release!r}.")
        if args.artifacts is not None:
            validate_assets(args.artifacts, release)
        print(f"Validated release {tag} ({'prerelease' if '-' in tag else 'stable'}).")
    elif args.artifacts is not None:
        parser.error("--artifacts requires a release tag in GITHUB_REF")
    else:
        print(f"Validated workspace version {package_native.VERSION} (non-tag build).")


if __name__ == "__main__":
    main()
