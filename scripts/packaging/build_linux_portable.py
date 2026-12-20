#!/usr/bin/env python3
"""Build portable Linux x86_64 release binaries inside the AlmaLinux 9 (glibc 2.34) container."""

from __future__ import annotations

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
CONTAINERFILE = Path(__file__).resolve().parent / "linux-build.Containerfile"
IMAGE_REPOSITORY = "eqntide-linux-builder"
DEFAULT_TARGET = "x86_64-unknown-linux-gnu"
SUPPORTED_ENGINES = ("podman", "docker")


def compute_image_tag(containerfile: Path = CONTAINERFILE) -> str:
    """Return a deterministic image tag keyed by the SHA-256 content hash of the Containerfile."""
    digest = hashlib.sha256(containerfile.read_bytes()).hexdigest()[:12]
    return f"{IMAGE_REPOSITORY}:{digest}"


def detect_container_engine(
    preferred: str | None = None,
    env: dict[str, str] | None = None,
    which=shutil.which,
) -> str:
    """Resolve `podman` or `docker` using explicit override, environment, or PATH lookup."""
    environment = os.environ if env is None else env
    explicit = (preferred or environment.get("EQNTIDE_CONTAINER_ENGINE", "")).strip()
    if explicit:
        if explicit not in SUPPORTED_ENGINES:
            raise RuntimeError(
                f"Unsupported container engine {explicit!r}; expected one of: {', '.join(SUPPORTED_ENGINES)}."
            )
        if which(explicit) is None:
            raise RuntimeError(f"Requested container engine {explicit!r} was not found in PATH.")
        return explicit

    for candidate in SUPPORTED_ENGINES:
        if which(candidate) is not None:
            return candidate
    raise RuntimeError(
        "No supported container engine (podman or docker) found in PATH. "
        "Install podman (Fedora) or docker (Ubuntu/Debian) to build portable Linux binaries."
    )


def is_selinux_enforcing(enforce_path: Path = Path("/sys/fs/selinux/enforce")) -> bool:
    """Return True when the host kernel reports SELinux in enforcing mode."""
    try:
        return enforce_path.read_text(encoding="utf-8").strip() == "1"
    except OSError:
        return False


def default_cargo_cache_dir(
    env: dict[str, str] | None = None,
    home: Path | None = None,
) -> Path:
    """Resolve the persistent portable Cargo cache directory outside the indexed repo tree."""
    environment = os.environ if env is None else env
    explicit = environment.get("EQNTIDE_PORTABLE_CARGO_HOME", "").strip()
    if explicit:
        return Path(explicit).expanduser()
    xdg_cache = environment.get("XDG_CACHE_HOME", "").strip()
    if xdg_cache:
        return Path(xdg_cache).expanduser() / "eqntide-portable-cargo"
    base_home = Path.home() if home is None else home
    return base_home / ".cache" / "eqntide-portable-cargo"


def resolve_build_tag(env: dict[str, str] | None = None) -> str:
    """Resolve the host build identity before entering the Git-free builder image."""
    environment = os.environ if env is None else env
    for key in ("EQNTIDE_BUILD_TAG", "GITHUB_REF_NAME"):
        value = environment.get(key, "").strip()
        if value:
            return value
    try:
        result = subprocess.run(
            ["git", "describe", "--tags", "--exact-match", "HEAD"],
            cwd=ROOT, capture_output=True, text=True, check=False,
        )
    except OSError:
        return ""
    return result.stdout.strip() if result.returncode == 0 else ""


def build_image_command(
    engine: str,
    image: str,
    containerfile: Path = CONTAINERFILE,
) -> list[str]:
    """Build the container image build command for the selected engine."""
    return [
        engine,
        "build",
        "-f",
        str(containerfile),
        "-t",
        image,
        str(containerfile.parent),
    ]


def build_container_run_command(
    engine: str,
    image: str,
    repo_root: Path,
    cargo_cache: Path,
    target: str = DEFAULT_TARGET,
    profile: str = "release",
    selinux_enforcing: bool = False,
    uid: int | None = None,
    gid: int | None = None,
    build_tag: str = "",
) -> list[str]:
    """Construct the container run command that compiles the Linux workspace binaries."""
    mount_suffix = ":Z" if (engine == "podman" and selinux_enforcing) else ""
    command = [engine, "run", "--rm"]
    if engine == "podman":
        command.append("--userns=keep-id")
    elif uid is not None and gid is not None:
        command.extend(["-u", f"{uid}:{gid}"])

    command.extend(
        [
            "-v",
            f"{repo_root}:/workspace{mount_suffix}",
            "-v",
            f"{cargo_cache}:/cargo-cache{mount_suffix}",
            "-w",
            "/workspace",
            "-e",
            "CARGO_HOME=/cargo-cache",
            "-e",
            f"EQNTIDE_BUILD_TAG={build_tag}",
            image,
            "cargo",
            "build",
            "--workspace",
            "--locked",
            "--target",
            target,
        ]
    )
    if profile == "release":
        command.append("--release")
    else:
        command.extend(["--profile", profile])
    return command


def ensure_image(
    engine: str,
    image: str,
    containerfile: Path = CONTAINERFILE,
    rebuild: bool = False,
    no_build: bool = False,
) -> None:
    """Ensure the builder image is available locally, building it unless skipped."""
    if not rebuild:
        inspect = subprocess.run(
            [engine, "image", "inspect", image],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
        if inspect.returncode == 0:
            return
    if no_build:
        raise RuntimeError(
            f"Container image {image!r} is not available locally and --no-build was specified."
        )
    subprocess.run(build_image_command(engine, image, containerfile), check=True)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--engine",
        choices=SUPPORTED_ENGINES,
        help="Container engine to use (defaults to EQNTIDE_CONTAINER_ENGINE, podman, then docker)",
    )
    parser.add_argument(
        "--image",
        help="Override the builder container image tag",
    )
    parser.add_argument(
        "--print-image-tag",
        action="store_true",
        help="Print the deterministic builder image tag and exit",
    )
    parser.add_argument(
        "--target",
        default=DEFAULT_TARGET,
        help=f"Rust Linux target triple (default: {DEFAULT_TARGET})",
    )
    parser.add_argument(
        "--profile",
        default="release",
        help="Cargo build profile (default: release)",
    )
    parser.add_argument(
        "--cargo-cache",
        type=Path,
        help="Host directory mounted as CARGO_HOME inside the builder container",
    )
    parser.add_argument(
        "--rebuild-image",
        action="store_true",
        help="Force rebuilding the builder container image",
    )
    parser.add_argument(
        "--no-build",
        action="store_true",
        help="Fail instead of building the container image if it is not already present locally",
    )
    args = parser.parse_args(argv)

    image = args.image or compute_image_tag(CONTAINERFILE)
    if args.print_image_tag:
        print(image)
        return 0

    if not args.target.endswith("-linux-gnu"):
        parser.error(f"Portable Linux container builds only support *-linux-gnu targets, got {args.target!r}.")

    engine = detect_container_engine(preferred=args.engine)
    ensure_image(
        engine=engine,
        image=image,
        containerfile=CONTAINERFILE,
        rebuild=args.rebuild_image,
        no_build=args.no_build,
    )

    cargo_cache = (args.cargo_cache.expanduser() if args.cargo_cache else default_cargo_cache_dir()).resolve()
    cargo_cache.mkdir(parents=True, exist_ok=True)
    (ROOT / "target").mkdir(parents=True, exist_ok=True)

    uid = os.getuid() if hasattr(os, "getuid") else None
    gid = os.getgid() if hasattr(os, "getgid") else None
    command = build_container_run_command(
        engine=engine,
        image=image,
        repo_root=ROOT.resolve(),
        cargo_cache=cargo_cache,
        target=args.target,
        profile=args.profile,
        selinux_enforcing=is_selinux_enforcing(),
        uid=uid,
        gid=gid,
        build_tag=resolve_build_tag(),
    )
    subprocess.run(command, check=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
