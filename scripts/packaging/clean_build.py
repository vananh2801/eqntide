#!/usr/bin/env python3
"""Prune stale EqnTide build artifacts without wiping third-party dependency caches.

Usage:
    python3 scripts/packaging/clean_build.py                 # cargo clean --workspace
    python3 scripts/packaging/clean_build.py --dry-run       # preview actions only
    python3 scripts/packaging/clean_build.py --all           # workspace + cross + doc + exports
    python3 scripts/packaging/clean_build.py --dist-keep 2   # also keep newest 2 dist/ versions
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
CROSS_TARGETS = ("x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc")
DIST_PLATFORMS = ("linux", "windows")
VERSION_DIR_RE = re.compile(r"^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$")


@dataclass(frozen=True)
class CleanPlan:
    """Planned cargo commands and directory removals for build cleanup."""

    cargo_commands: tuple[tuple[str, ...], ...]
    remove_dirs: tuple[Path, ...]


def version_sort_key(name: str) -> tuple[int, tuple[int, int, int], int, tuple[tuple[int, int | str], ...], str]:
    """Order release version directory names semantically (stable > prerelease for same X.Y.Z)."""
    match = VERSION_DIR_RE.match(name)
    if not match:
        return (0, (0, 0, 0), 0, (), name)
    major, minor, patch = int(match.group(1)), int(match.group(2)), int(match.group(3))
    prerelease = match.group(4)
    if prerelease is None:
        return (1, (major, minor, patch), 1, (), name)
    parts: list[tuple[int, int | str]] = []
    for token in prerelease.split("."):
        if token.isdigit():
            parts.append((0, int(token)))
        else:
            parts.append((1, token))
    return (1, (major, minor, patch), 0, tuple(parts), name)


def select_stale_dist_dirs(dist_root: Path, keep_count: int) -> list[Path]:
    """Return older platform version directories under `dist/` beyond `keep_count` newest."""
    if keep_count < 0:
        raise ValueError("keep_count must be >= 0")
    stale: list[Path] = []
    for platform in DIST_PLATFORMS:
        platform_dir = dist_root / platform
        if not platform_dir.is_dir():
            continue
        version_dirs = [entry for entry in platform_dir.iterdir() if entry.is_dir()]
        version_dirs.sort(key=lambda entry: version_sort_key(entry.name), reverse=True)
        stale.extend(version_dirs[keep_count:])
    return stale


def build_clean_plan(
    *,
    root: Path = ROOT,
    include_cross: bool = False,
    include_doc: bool = False,
    include_exports: bool = False,
    dist_keep: int | None = None,
    dry_run: bool = False,
) -> CleanPlan:
    """Construct the ordered cleanup plan."""
    dry_flag = ("--dry-run",) if dry_run else ()
    cargo_commands: list[tuple[str, ...]] = [
        ("cargo", "clean", "--workspace", *dry_flag),
    ]
    if include_doc:
        cargo_commands.append(("cargo", "clean", "--doc", *dry_flag))

    remove_dirs: list[Path] = []
    target_root = root / "target"
    if include_cross:
        for triple in CROSS_TARGETS:
            triple_dir = target_root / triple
            if triple_dir.exists():
                remove_dirs.append(triple_dir)
    if include_exports:
        exports_dir = target_root / "test_exports"
        if exports_dir.exists():
            remove_dirs.append(exports_dir)
    if dist_keep is not None:
        remove_dirs.extend(select_stale_dist_dirs(root / "dist", dist_keep))

    return CleanPlan(cargo_commands=tuple(cargo_commands), remove_dirs=tuple(remove_dirs))


def dir_size_bytes(directory: Path) -> int:
    """Return approximate total file size in bytes under a directory."""
    total = 0
    for item in directory.rglob("*"):
        if item.is_file() and not item.is_symlink():
            try:
                total += item.stat().st_size
            except OSError:
                continue
    return total


def format_mib(num_bytes: int) -> str:
    """Format a byte count as human-readable MiB/GiB."""
    gib = 1024 ** 3
    mib = 1024 ** 2
    if num_bytes >= gib:
        return f"{num_bytes / gib:.2f} GiB"
    return f"{num_bytes / mib:.1f} MiB"


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    """Parse CLI arguments."""
    parser = argparse.ArgumentParser(
        description="Clean stale EqnTide workspace build artifacts while keeping third-party crates warm."
    )
    parser.add_argument("--dry-run", action="store_true", help="Preview cleanup actions without deleting files.")
    parser.add_argument("--cross", action="store_true", help="Also remove target/x86_64-* cross/portable release outputs.")
    parser.add_argument("--doc", action="store_true", help="Also run `cargo clean --doc`.")
    parser.add_argument("--exports", action="store_true", help="Also remove `target/test_exports`.")
    parser.add_argument("--all", action="store_true", help="Enable --cross, --doc, and --exports (leaves dist/ untouched).")
    parser.add_argument(
        "--dist-keep",
        type=int,
        default=None,
        metavar="N",
        help="Optionally keep only the N newest version folders per platform under dist/.",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    """CLI entrypoint."""
    args = parse_args(argv)
    if args.dist_keep is not None and args.dist_keep < 0:
        print("Error: --dist-keep must be >= 0")
        return 2

    plan = build_clean_plan(
        root=ROOT,
        include_cross=args.cross or args.all,
        include_doc=args.doc or args.all,
        include_exports=args.exports or args.all,
        dist_keep=args.dist_keep,
        dry_run=args.dry_run,
    )

    mode_label = "dry-run" if args.dry_run else "clean"
    print(f"==> [EqnTide clean_build] mode={mode_label}")
    for command in plan.cargo_commands:
        print(f"  run: {' '.join(command)}")
        result = subprocess.run(command, cwd=ROOT)
        if result.returncode != 0:
            return result.returncode

    reclaimed = 0
    for directory in plan.remove_dirs:
        rel_display = directory.relative_to(ROOT) if directory.is_relative_to(ROOT) else directory
        size_bytes = dir_size_bytes(directory)
        reclaimed += size_bytes
        if args.dry_run:
            print(f"  would remove: {rel_display} ({format_mib(size_bytes)})")
        else:
            print(f"  removing: {rel_display} ({format_mib(size_bytes)})")
            shutil.rmtree(directory)

    if plan.remove_dirs:
        verb = "Would reclaim" if args.dry_run else "Reclaimed"
        print(f"{verb} {format_mib(reclaimed)} from {len(plan.remove_dirs)} extra directory(s).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
