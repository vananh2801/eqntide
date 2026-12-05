#!/usr/bin/env python3
"""Enforce product package boundaries across normal/build and target-specific dependencies."""

import argparse
from collections import deque
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
ALLOWED_WORKSPACE = {
    "eqntide": frozenset(),
    "eqntide-editor": frozenset(("eqntide",)),
    "eqntide-bridge": frozenset(("eqntide",)),
    "eqntide-cli": frozenset(("eqntide", "eqntide-bridge")),
    "eqntide-desktop": frozenset(("eqntide", "eqntide-editor", "eqntide-bridge")),
}
HEADLESS_LIBRARIES = frozenset(("eqntide", "eqntide-editor"))
FORBIDDEN_ADAPTERS = frozenset((
    "clap", "clap_builder", "clap_derive", "tiny_http", "axum", "actix-web",
    "warp", "rouille", "eframe", "egui", "winit", "wgpu", "glutin",
    "softbuffer", "hdrshot-egui-backend",
))
UI_PREFIXES = ("egui-", "egui_", "wgpu-", "winit-", "glutin-")


def production_edges(node):
    """Keep normal/build edges for every target; ignore only dev-only edges."""
    return sorted({
        dependency["pkg"] for dependency in node.get("deps", [])
        if any(kind.get("kind") in (None, "normal", "build")
               for kind in dependency.get("dep_kinds", [{"kind": None}]))
    })


def check_metadata(metadata):
    """Return actionable forbidden dependency paths from resolved Cargo metadata."""
    packages = {package["id"]: package for package in metadata.get("packages", [])}
    members = set(metadata.get("workspace_members", []))
    resolution = metadata.get("resolve")
    if not members or not isinstance(resolution, dict):
        return ["Full Cargo metadata with workspace_members and dependency resolution is required."]
    nodes = {node["id"]: node for node in resolution.get("nodes", [])}
    if any(identity not in packages or identity not in nodes for identity in members):
        return ["Workspace members are missing package or dependency-node metadata."]
    names = {packages[identity]["name"] for identity in members}
    issues = []
    for name in sorted(ALLOWED_WORKSPACE.keys() - names):
        issues.append(f"Missing product workspace package: {name}")
    for name in sorted(names - ALLOWED_WORKSPACE.keys()):
        issues.append(f"No architecture rule is declared for workspace package: {name}")

    def describe(path):
        return " -> ".join(packages[identity]["name"] for identity in path)

    for origin in sorted(members, key=lambda identity: packages[identity]["name"]):
        origin_name = packages[origin]["name"]
        if origin_name not in ALLOWED_WORKSPACE:
            continue
        pending = deque([(origin, [origin])])
        visited = {origin}
        while pending:
            current, path = pending.popleft()
            for dependency in production_edges(nodes.get(current, {})):
                if dependency not in packages or dependency not in nodes:
                    issues.append(f"Incomplete dependency metadata after {describe(path)}: {dependency}")
                    continue
                extended = path + [dependency]
                name = packages[dependency]["name"]
                if dependency in path:
                    issues.append("Cyclic production dependency: " + describe(extended))
                    continue
                if dependency in members and name not in ALLOWED_WORKSPACE[origin_name]:
                    issues.append("Forbidden workspace dependency: " + describe(extended))
                    continue
                if origin_name in HEADLESS_LIBRARIES and (
                    name in FORBIDDEN_ADAPTERS or name.startswith(UI_PREFIXES)
                ):
                    issues.append("Application adapter in headless library: " + describe(extended))
                    continue
                if dependency not in visited:
                    visited.add(dependency)
                    pending.append((dependency, extended))
    return sorted(set(issues))


def read_metadata(offline=False):
    """Resolve every feature and target declaration without compiling any package."""
    command = [
        "cargo", "metadata", "--format-version", "1", "--all-features", "--locked",
        "--manifest-path", str(ROOT / "Cargo.toml"),
    ]
    if offline:
        command.append("--offline")
    result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, check=False)
    if result.returncode:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip())
    return json.loads(result.stdout)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--metadata", type=Path, help="Check an existing full Cargo metadata JSON file")
    parser.add_argument("--offline", action="store_true", help="Use only cached dependency metadata")
    args = parser.parse_args()
    try:
        metadata = json.loads(args.metadata.read_text(encoding="utf-8")) if args.metadata else read_metadata(args.offline)
        issues = check_metadata(metadata)
    except (OSError, ValueError, KeyError, RuntimeError) as error:
        print(f"Workspace architecture check failed: {error}", file=sys.stderr)
        return 1
    if issues:
        print("\n".join(issues), file=sys.stderr)
        return 1
    print(f"Workspace architecture valid ({len(metadata['workspace_members'])} packages).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
