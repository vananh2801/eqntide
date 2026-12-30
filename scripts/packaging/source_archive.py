"""Build and verify the source download for a single immutable release revision."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib

from package_native import SUPPORTED_TARGETS, ROOT, resolve_release_version, source_name

# Use committed inputs only. Keep local configuration, caches and build products out.
INPUTS = (
    ".cargo/config.toml", ".github/workflows", ".agents/skills", ".gitattributes",
    "Cargo.toml", "Cargo.lock", "LICENSE", "LICENSE-MIT", "NOTICE", "README.md",
    "CONTRIBUTING.md", "CHANGELOG.md", "deny.toml", "apps", "crates", "vendor",
    "addins", "assets", "scripts", "locales", "docs", "tests",
)


def revision():
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()


def instructions(release):
    return f"""# Rebuilding EqnTide {release}

Use a stable Rust toolchain and the platform prerequisites in README.md.
Run from the extracted directory. Keep the tag set for packaging too.
The locked crate sources are in registry-src. Local patches stay in vendor.

Linux

    export EQNTIDE_BUILD_TAG=v{release}
    cargo build --release --workspace --frozen
    python3 scripts/packaging/package_native.py --print-version

Windows PowerShell

    $env:EQNTIDE_BUILD_TAG = 'v{release}'
    cargo build --release --workspace --frozen
    python scripts/packaging/package_native.py --print-version

The package label and both binaries' --version output should identify {release}.
See README.md for add-in prerequisites and platform packaging commands.
"""


def snapshot(folder, release):
    """Export the selected commit and vendor exactly its dependency resolution."""
    commit = revision()
    with tempfile.TemporaryFile() as stream:
        subprocess.run(["git", "archive", commit, "--", *INPUTS], cwd=ROOT, stdout=stream, check=True)
        stream.seek(0)
        with tarfile.open(fileobj=stream) as archive:
            archive.extractall(folder, filter="data")
    config = subprocess.check_output(
        ["cargo", "vendor", "--locked", "--versioned-dirs", "registry-src"], cwd=folder, text=True
    )
    with (folder / ".cargo/config.toml").open("a", encoding="utf-8") as stream:
        stream.write("\n" + config)
    (folder / "SOURCE.json").write_text(json.dumps({"commit": commit, "release": release}) + "\n")
    (folder / "BUILD.md").write_text(instructions(release), encoding="utf-8")


def validate_tree(folder, release, commit):
    """Fail closed on label drift, missing tracked files and missing locked crates."""
    identity = json.loads((folder / "SOURCE.json").read_text())
    if identity != {"commit": commit, "release": release}:
        raise ValueError(f"Expected source {release} at {commit}, got {identity}")
    if (folder / "BUILD.md").read_text(encoding="utf-8") != instructions(release):
        raise ValueError(f"Incorrect build instructions for {release}")
    manifest = tomllib.loads((folder / "Cargo.toml").read_text(encoding="utf-8"))
    if manifest["workspace"]["package"]["version"] != release.split("-")[0]:
        raise ValueError(f"Source version does not match {release}")
    tracked = subprocess.check_output(
        ["git", "ls-tree", "-rz", "--name-only", commit, "--", *INPUTS], cwd=ROOT
    )
    for name in tracked.decode().rstrip("\0").split("\0"):
        if not (folder / name).is_file():
            raise ValueError(f"Missing source input: {name}")
    lock = tomllib.loads((folder / "Cargo.lock").read_text(encoding="utf-8"))
    for package in lock["package"]:
        if "source" in package:
            name = f"{package['name']}-{package['version']}"
            checksum = folder / "registry-src" / name / ".cargo-checksum.json"
            if not checksum.is_file() or json.loads(checksum.read_text())["package"] != package["checksum"]:
                raise ValueError(f"Missing or incorrect dependency: {name}")
    with tempfile.TemporaryDirectory() as cache:
        subprocess.run(["cargo", "metadata", "--format-version", "1", "--frozen"],
                       cwd=folder, env=dict(os.environ, CARGO_HOME=cache),
                       check=True, stdout=subprocess.DEVNULL)


def verify(archive_path, destination, release):
    """Extract into a fresh directory, never into a checkout or previous build."""
    destination.mkdir(parents=True, exist_ok=False)
    with tarfile.open(archive_path, "r:xz") as archive:
        archive.extractall(destination, filter="data")
    folder = destination / f"eqntide-{release}"
    validate_tree(folder, release, revision())
    return folder


def build(output, release):
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as temporary:
        root = Path(temporary)
        folder = root / f"eqntide-{release}"
        folder.mkdir()
        snapshot(folder, release)
        staged = root / output.name
        with tarfile.open(staged, "w:xz", preset=1) as archive:
            archive.add(folder, arcname=folder.name)
        verify(staged, root / "check", release)
        staged.replace(output)


def check_version(tool, observed, release):
    if observed.strip().split()[-1:] != [release]:
        raise ValueError(f"{tool}: expected {release}, got {observed.strip()!r}")


def build_and_check(folder, release, target, image, cache):
    """Check the packager and both binaries against the same explicit tag."""
    env = dict(os.environ)
    for key in ("GITHUB_REF_NAME", "GITHUB_REF", "EQNTIDE_BUILD_TAG", "CARGO_TARGET_DIR"):
        env.pop(key, None)
    env["EQNTIDE_BUILD_TAG"] = "v" + release
    env["CARGO_HOME"] = str(cache)
    if SUPPORTED_TARGETS[target] == "linux":
        command = [sys.executable, "scripts/packaging/build_linux_portable.py", "--target", target,
                   "--engine", "docker", "--image", image, "--no-build", "--cargo-cache", str(cache)]
    else:
        command = ["cargo", "build", "--workspace", "--release", "--frozen", "--target", target]
    subprocess.run(command, cwd=folder, env=env, check=True)
    label = subprocess.check_output([sys.executable, "scripts/packaging/package_native.py", "--print-version"],
                                    cwd=folder, env=env, text=True)
    check_version("packager", label, release)
    relative = Path("target") / target / "release"
    binaries = []
    for app in ("eqntide-cli", "eqntide-desktop"):
        binary = folder / relative / (app + (".exe" if os.name == "nt" else ""))
        observed = subprocess.check_output([binary, "--version"], cwd=folder, env=env, text=True)
        check_version(app, observed, release)
        binaries.append(binary)
    print(f"Verified packager, CLI and desktop for {release} on {target}", flush=True)
    return binaries


def rebuild(folder, release, target, image, check_channels=False):
    """Run optional channel checks first so only the archive's binaries are staged."""
    if check_channels:
        base = release.split("-")[0]
        for label in (base, base + "-beta.1", base + "-rc.1"):
            if label != release:
                with tempfile.TemporaryDirectory(dir=folder.parent) as cache:
                    build_and_check(folder, label, target, image, cache)
    with tempfile.TemporaryDirectory(dir=folder.parent) as cache:
        binaries = build_and_check(folder, release, target, image, cache)
    for binary in binaries:
        destination = ROOT / binary.relative_to(folder)
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(binary, destination)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "dist")
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--extract", type=Path, help="Verify and retain the tree for an offline build")
    parser.add_argument("--target", choices=SUPPORTED_TARGETS, help="Rebuild extracted sources for CI")
    parser.add_argument("--image", help="Pinned Linux build image")
    parser.add_argument("--check-channels", action="store_true", help="Also test stable, beta and RC labels")
    args = parser.parse_args()
    if args.check_channels and not args.target:
        parser.error("Channel checks require --target")
    if args.target and (not args.extract or (SUPPORTED_TARGETS[args.target] == "linux" and not args.image)):
        parser.error("Rebuilding requires --extract and a Linux --image on Linux")
    release = resolve_release_version()
    path = args.output / "source" / release / source_name(release)
    if args.extract:
        folder = verify(path, args.extract.resolve(), release)
        if args.target:
            rebuild(folder, release, args.target, args.image, args.check_channels)
        print(folder)
    elif args.verify:
        with tempfile.TemporaryDirectory() as temporary:
            verify(path, Path(temporary) / "check", release)
    else:
        build(path, release)
        print(path)


if __name__ == "__main__":
    main()
