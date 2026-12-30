"""Build native CI packages from the checkout and verify their release labels."""

import argparse
import os
import subprocess
import sys

from package_native import ROOT, SUPPORTED_TARGETS, resolve_release_version


def build_labels(release, check_channels):
    """Build the requested release last so only its binaries reach packaging."""
    if check_channels:
        base = release.split("-")[0]
        for label in (base, base + "-beta.1", base + "-rc.1"):
            if label != release:
                yield label
    yield release


def check_version(tool, observed, release):
    if observed.strip().split()[-1:] != [release]:
        raise ValueError(f"{tool}: expected {release}, got {observed.strip()!r}")


def build_and_check(release, target, image):
    env = dict(os.environ, EQNTIDE_BUILD_TAG="v" + release)
    env.pop("CARGO_TARGET_DIR", None)
    if SUPPORTED_TARGETS[target] == "linux":
        command = [sys.executable, "scripts/packaging/build_linux_portable.py", "--target", target,
                   "--engine", "docker", "--image", image, "--no-build"]
    else:
        command = ["cargo", "build", "--workspace", "--release", "--locked", "--target", target]
    subprocess.run(command, cwd=ROOT, env=env, check=True)
    label = subprocess.check_output([sys.executable, "scripts/packaging/package_native.py", "--print-version"],
                                    cwd=ROOT, env=env, text=True)
    check_version("packager", label, release)
    for app in ("eqntide-cli", "eqntide-desktop"):
        binary = ROOT / "target" / target / "release" / (app + (".exe" if os.name == "nt" else ""))
        observed = subprocess.check_output([binary, "--version"], cwd=ROOT, env=env, text=True)
        check_version(app, observed, release)
    print(f"Verified packager, CLI and desktop for {release} on {target}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, choices=SUPPORTED_TARGETS)
    parser.add_argument("--image", help="Pinned Linux build image")
    parser.add_argument("--check-channels", action="store_true", help="Also test stable, beta and RC labels")
    args = parser.parse_args()
    if SUPPORTED_TARGETS[args.target] == "linux" and not args.image:
        parser.error("Linux builds require --image")
    for release in build_labels(resolve_release_version(), args.check_channels):
        build_and_check(release, args.target, args.image)


if __name__ == "__main__":
    main()
