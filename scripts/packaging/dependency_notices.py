"""Collect upstream notices for the locked native Cargo dependency graphs."""

from collections import defaultdict
from functools import cache
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
LICENSES = Path(__file__).with_name("licenses")


def license_files(package):
    """Read notices shipped in crate packages, including embedded font licenses."""
    folder = Path(package["manifest_path"]).parent
    files = [path for path in folder.iterdir() if path.is_file() and
             path.name.lower().startswith(("license", "licence", "notice", "copyright", "copying"))]
    if not files:
        # Some crates publish only a manifest declaration in the registry.
        if "Apache-2.0" in package["license"]:
            files.append(ROOT / "vendor/hdrshot-egui-backend/LICENSE-APACHE")
        elif package["name"] == "drm-fourcc" and package["license"] == "MIT":
            files.append(LICENSES / "drm-fourcc-MIT.txt")
        elif package["license"] in ("BSL-1.0", "MPL-2.0"):
            files.append(LICENSES / (package["license"] + ".txt"))
        else:
            raise ValueError(f"Missing license text for {package['name']}")
    if package["name"] == "epaint_default_fonts":
        files.extend((folder / "fonts").glob("*.txt"))
    return sorted(files)


@cache
def dependency_notices():
    """Group identical texts while preserving individual copyright notices."""
    command = ["cargo", "metadata", "--locked", "--format-version", "1",
               "--filter-platform", "x86_64-unknown-linux-gnu",
               "--filter-platform", "x86_64-pc-windows-msvc"]
    metadata = json.loads(subprocess.check_output(command, cwd=ROOT))
    members = set(metadata["workspace_members"])
    groups = defaultdict(list)
    for package in metadata["packages"]:
        if package["id"] in members:
            continue
        label = f"{package['name']} {package['version']} ({package['license']})"
        for path in license_files(package):
            body = path.read_text(encoding="utf-8").strip()
            if not body:
                raise ValueError(f"Empty license for {label} in {path.name}")
            groups[body].append(label)
    sections = ["Cargo dependency notices for Windows and Linux, including build tools"]
    for body, labels in groups.items():
        sections.append("\n".join(sorted(set(labels))) + "\n\n" + body)
    return ("\n\n" + "=" * 72 + "\n\n").join(sections) + "\n"
