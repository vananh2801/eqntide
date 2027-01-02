#!/usr/bin/env python3
"""Diff-aware local and CI-parity verification runner for EqnTide.

Usage:
    python3 scripts/checks/verify.py --fast   # Diff-scoped pre-commit gate (default)
    python3 scripts/checks/verify.py --full   # Full workspace CI/release parity gate
    python3 scripts/checks/verify.py --dry-run
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass, field
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]

ALL_CRATES = (
    "eqntide",
    "eqntide-editor",
    "eqntide-bridge",
    "eqntide-cli",
    "eqntide-desktop",
)

CRATE_PREFIXES = (
    ("crates/eqntide/", "eqntide"),
    ("crates/eqntide-editor/", "eqntide-editor"),
    ("crates/eqntide-bridge/", "eqntide-bridge"),
    ("apps/cli/", "eqntide-cli"),
    ("apps/desktop/", "eqntide-desktop"),
)

# Direct + transitive reverse workspace dependents for each crate.
CRATE_DEPENDENTS = {
    "eqntide": ALL_CRATES,
    "eqntide-editor": ("eqntide-editor", "eqntide-desktop"),
    "eqntide-bridge": ("eqntide-bridge", "eqntide-cli", "eqntide-desktop"),
    "eqntide-cli": ("eqntide-cli",),
    "eqntide-desktop": ("eqntide-desktop",),
}

FULL_PY_COMPILE_TARGETS = (
    "scripts/checks/check_workspace.py",
    "scripts/checks/verify.py",
    "scripts/sync_addin_locales.py",
    "scripts/sync_addin_shared.py",
    "scripts/packaging/workspace_version.py",
    "scripts/packaging/build_linux_portable.py",
    "scripts/packaging/build_native.py",
    "scripts/packaging/clean_build.py",
    "scripts/packaging/package_native.py",
    "scripts/packaging/check_release.py",
    "scripts/install/configure_wps.py",
    "scripts/install/install-session-addins.py",
    "addins/shared/customui.py",
    "addins/shared/vba_ole2.py",
    "addins/shared/vba_project.py",
    "addins/word/build_dotm.py",
    "addins/powerpoint/build_ppam.py",
)


@dataclass(frozen=True)
class CheckStep:
    """One command step scheduled by the verification runner."""

    label: str
    command: tuple[str, ...]
    env_overrides: dict[str, str] = field(default_factory=dict)


def normalize_path(raw_path: str) -> str:
    """Normalize git or CLI path strings to forward-slash repo-relative form."""
    return raw_path.strip().replace("\\", "/").lstrip("./")


def detect_changed_files(root: Path = ROOT, base_ref: str | None = None) -> list[str]:
    """Collect tracked diffs and untracked non-ignored files from git."""
    changed: set[str] = set()
    if base_ref:
        diff_proc = subprocess.run(
            ["git", "diff", "--name-only", f"{base_ref}...HEAD"],
            cwd=root,
            capture_output=True,
            text=True,
            check=True,
        )
        for line in diff_proc.stdout.splitlines():
            if line.strip():
                changed.add(normalize_path(line))
    status_proc = subprocess.run(
        ["git", "status", "--porcelain", "--untracked-files=all"],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    )
    for line in status_proc.stdout.splitlines():
        if len(line) < 4:
            continue
        entry = line[3:].strip()
        if " -> " in entry:
            entry = entry.split(" -> ", 1)[1].strip()
        if entry.startswith('"') and entry.endswith('"'):
            entry = entry[1:-1]
        if entry:
            changed.add(normalize_path(entry))
    return sorted(changed)


def resolve_affected_crates(changed_files: list[str]) -> list[str]:
    """Compute affected workspace crates in deterministic workspace order."""
    affected: set[str] = set()
    for rel_path in changed_files:
        path = normalize_path(rel_path)
        if path in {"Cargo.toml", "Cargo.lock"} or path.startswith((".cargo/", "vendor/", "assets/")):
            affected.update(ALL_CRATES)
            continue
        if path.startswith("locales/"):
            affected.add("eqntide-desktop")
            continue
        for prefix, crate_name in CRATE_PREFIXES:
            if path.startswith(prefix):
                affected.update(CRATE_DEPENDENTS[crate_name])
                break
    return [crate for crate in ALL_CRATES if crate in affected]


def cargo_scope_args(crates: list[str]) -> tuple[str, ...]:
    """Return `--workspace` when all crates are affected, else `-p <crate>` flags."""
    if len(crates) == len(ALL_CRATES):
        return ("--workspace",)
    args: list[str] = []
    for crate in crates:
        args.extend(("-p", crate))
    return tuple(args)


def is_cargo_manifest_or_policy(path: str) -> bool:
    """Return True if path touches workspace manifests, lockfile, or deny policy."""
    return (
        path in {"Cargo.toml", "Cargo.lock", "deny.toml"}
        or path.endswith("/Cargo.toml")
    )


def plan_checks(
    changed_files: list[str],
    *,
    mode: str = "fast",
    include_doc: bool = False,
    python_exe: str = sys.executable,
    has_cargo_deny: bool = True,
    has_wps_node_modules: bool = True,
    root: Path = ROOT,
) -> list[CheckStep]:
    """Build the ordered list of verification steps for `--fast` or `--full` mode."""
    normalized = [normalize_path(item) for item in changed_files if item.strip()]
    steps: list[CheckStep] = []

    if mode == "full":
        steps.extend([
            CheckStep("Rust formatting", ("cargo", "fmt", "--all", "--check")),
            CheckStep(
                "Workspace clippy",
                ("cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"),
            ),
            CheckStep(
                "Workspace tests",
                ("cargo", "test", "--workspace", "--all-targets", "--locked"),
            ),
            CheckStep(
                "Workspace rustdoc",
                ("cargo", "doc", "--workspace", "--no-deps", "--locked"),
                env_overrides={"RUSTDOCFLAGS": "-D warnings"},
            ),
            CheckStep("Workspace architecture", (python_exe, "scripts/checks/check_workspace.py")),
            CheckStep("Release validation", (python_exe, "scripts/packaging/check_release.py")),
            CheckStep("Add-in locale sync", (python_exe, "scripts/sync_addin_locales.py", "--check")),
            CheckStep("Add-in shared sync", (python_exe, "scripts/sync_addin_shared.py", "--check")),
            CheckStep("Ribbon/app icons", (python_exe, "scripts/assets/render_icons.py", "--check")),
            CheckStep("Desktop palette SVGs", (python_exe, "scripts/assets/generate_palette_icons.py", "--check")),
        ])
        existing_py = [path for path in FULL_PY_COMPILE_TARGETS if (root / path).exists()]
        if existing_py:
            steps.append(CheckStep("Python syntax", (python_exe, "-m", "py_compile", *existing_py)))
        steps.append(
            CheckStep(
                "Python unit tests",
                (python_exe, "-m", "unittest", "discover", "-s", "tests/python", "-p", "test_*.py"),
            )
        )
        steps.append(CheckStep("WPS script syntax", ("node", "scripts/checks/check_addin_scripts.js")))
        if not has_wps_node_modules:
            steps.append(CheckStep("Install WPS test deps", ("npm", "ci", "--prefix", "tests/wps")))
        steps.append(CheckStep("WPS Node regression tests", ("npm", "test", "--prefix", "tests/wps")))
        if has_cargo_deny:
            steps.append(
                CheckStep(
                    "Dependency policy (cargo-deny)",
                    (
                        "cargo",
                        "deny",
                        "--all-features",
                        "--workspace",
                        "--locked",
                        "check",
                        "advisories",
                        "licenses",
                        "bans",
                        "sources",
                    ),
                )
            )
        return steps

    # Fast (diff-scoped) mode.
    affected_crates = resolve_affected_crates(normalized)
    if affected_crates:
        scope = cargo_scope_args(affected_crates)
        scope_label = "workspace" if scope == ("--workspace",) else ", ".join(affected_crates)
        steps.append(CheckStep("Rust formatting", ("cargo", "fmt", "--all", "--check")))
        steps.append(
            CheckStep(
                f"Rust clippy ({scope_label})",
                ("cargo", "clippy", *scope, "--all-targets", "--locked", "--", "-D", "warnings"),
            )
        )
        steps.append(
            CheckStep(
                f"Rust tests ({scope_label})",
                ("cargo", "test", *scope, "--all-targets", "--locked"),
            )
        )

    if include_doc:
        steps.append(
            CheckStep(
                "Workspace rustdoc",
                ("cargo", "doc", "--workspace", "--no-deps", "--locked"),
                env_overrides={"RUSTDOCFLAGS": "-D warnings"},
            )
        )

    needs_workspace_arch = any(
        is_cargo_manifest_or_policy(path)
        or path == "scripts/checks/check_workspace.py"
        or path in {"LICENSE", "NOTICE"}
        for path in normalized
    )
    if needs_workspace_arch:
        steps.append(CheckStep("Workspace architecture", (python_exe, "scripts/checks/check_workspace.py")))

    needs_release_check = any(
        is_cargo_manifest_or_policy(path)
        or path == "CHANGELOG.md"
        or path.startswith("scripts/packaging/")
        for path in normalized
    )
    if needs_release_check:
        steps.append(CheckStep("Release validation", (python_exe, "scripts/packaging/check_release.py")))

    if any(path.startswith("locales/") or path == "scripts/sync_addin_locales.py" for path in normalized):
        steps.append(CheckStep("Add-in locale sync", (python_exe, "scripts/sync_addin_locales.py", "--check")))

    if any(path.startswith("addins/shared/") or path == "scripts/sync_addin_shared.py" for path in normalized):
        steps.append(CheckStep("Add-in shared sync", (python_exe, "scripts/sync_addin_shared.py", "--check")))

    if any(path.startswith(("assets/", "scripts/assets/")) for path in normalized):
        steps.append(CheckStep("Ribbon/app icons", (python_exe, "scripts/assets/render_icons.py", "--check")))
        steps.append(CheckStep("Desktop palette SVGs", (python_exe, "scripts/assets/generate_palette_icons.py", "--check")))

    changed_py = [path for path in normalized if path.endswith(".py") and (root / path).exists()]
    if changed_py:
        steps.append(CheckStep("Python syntax (changed)", (python_exe, "-m", "py_compile", *changed_py)))

    needs_python_tests = any(
        path.startswith((
            "scripts/",
            "tests/python/",
            "addins/word/",
            "addins/powerpoint/",
            "addins/shared/",
            ".github/workflows/",
            "assets/",
            "locales/",
        ))
        or path in {"tests/run_all.bat", "tests/run_all.sh", "Cargo.toml", "CHANGELOG.md"}
        for path in normalized
    )
    if needs_python_tests:
        steps.append(
            CheckStep(
                "Python unit tests",
                (python_exe, "-m", "unittest", "discover", "-s", "tests/python", "-p", "test_*.py"),
            )
        )

    needs_wps_tests = any(
        path.startswith(("addins/wps-docs/", "addins/wps-slides/", "addins/shared/", "tests/wps/"))
        or path == "scripts/checks/check_addin_scripts.js"
        for path in normalized
    )
    if needs_wps_tests:
        steps.append(CheckStep("WPS script syntax", ("node", "scripts/checks/check_addin_scripts.js")))
        if not has_wps_node_modules:
            steps.append(CheckStep("Install WPS test deps", ("npm", "ci", "--prefix", "tests/wps")))
        steps.append(CheckStep("WPS Node regression tests", ("npm", "test", "--prefix", "tests/wps")))

    needs_deny = any(is_cargo_manifest_or_policy(path) for path in normalized)
    if needs_deny and has_cargo_deny:
        steps.append(
            CheckStep(
                "Dependency policy (cargo-deny)",
                (
                    "cargo",
                    "deny",
                    "--all-features",
                    "--workspace",
                    "--locked",
                    "check",
                    "advisories",
                    "licenses",
                    "bans",
                    "sources",
                ),
            )
        )

    return steps


def is_cargo_deny_installed() -> bool:
    """Return True when `cargo-deny` is available on PATH."""
    return shutil.which("cargo-deny") is not None


def detect_python_env_with_oletools(base_env: dict[str, str]) -> dict[str, str]:
    """Attach user-local site-packages when olefile/oletools are installed there."""
    probe = subprocess.run(
        [sys.executable, "-c", "import olefile, oletools"],
        env=base_env,
        capture_output=True,
    )
    if probe.returncode == 0:
        return base_env
    home = Path.home()
    for candidate in sorted((home / ".local" / "lib").glob("python*/site-packages")):
        if (candidate / "oletools").is_dir():
            env = dict(base_env)
            existing = env.get("PYTHONPATH", "")
            env["PYTHONPATH"] = f"{candidate}{os.pathsep}{existing}" if existing else str(candidate)
            return env
    return base_env


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    """Parse command-line options for verify.py."""
    parser = argparse.ArgumentParser(description="Run diff-scoped (--fast) or full (--full) EqnTide verification.")
    mode_group = parser.add_mutually_exclusive_group()
    mode_group.add_argument("--fast", action="store_true", help="Diff-scoped pre-commit gate (default).")
    mode_group.add_argument("--full", action="store_true", help="Full workspace CI/release parity gate.")
    parser.add_argument("--base", help="Optional git base ref to include committed branch diff in --fast mode.")
    parser.add_argument("--files", nargs="*", help="Explicit repo-relative changed file list (overrides git detection).")
    parser.add_argument("--doc", action="store_true", help="Include workspace rustdoc check in --fast mode.")
    parser.add_argument("--dry-run", action="store_true", help="Print scheduled commands without executing them.")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    """CLI entrypoint."""
    args = parse_args(argv)
    mode = "full" if args.full else "fast"
    changed_files: list[str] = []
    if mode == "fast":
        changed_files = (
            [normalize_path(item) for item in args.files]
            if args.files is not None
            else detect_changed_files(ROOT, base_ref=args.base)
        )

    has_deny = is_cargo_deny_installed()
    has_node_modules = (ROOT / "tests" / "wps" / "node_modules").is_dir()
    steps = plan_checks(
        changed_files,
        mode=mode,
        include_doc=args.doc,
        python_exe=sys.executable,
        has_cargo_deny=has_deny,
        has_wps_node_modules=has_node_modules,
        root=ROOT,
    )

    print(f"==> [EqnTide verify] mode={mode}, steps={len(steps)}")
    if mode == "fast":
        print(f"    changed files: {len(changed_files)}")
    if not has_deny and (mode == "full" or any(is_cargo_manifest_or_policy(item) for item in changed_files)):
        print("    warning: cargo-deny not found on PATH; skipping dependency policy check")
    if not steps:
        print("No applicable verification checks for the current diff.")
        return 0

    base_env = detect_python_env_with_oletools(dict(os.environ))
    total_start = time.monotonic()
    for index, step in enumerate(steps, start=1):
        env_prefix = " ".join(f"{key}={value!r}" for key, value in step.env_overrides.items())
        cmd_display = " ".join(step.command)
        full_display = f"{env_prefix} {cmd_display}".strip()
        print(f"[{index}/{len(steps)}] {step.label}: {full_display}")
        if args.dry_run:
            continue
        step_env = dict(base_env)
        step_env.update(step.env_overrides)
        step_start = time.monotonic()
        result = subprocess.run(step.command, cwd=ROOT, env=step_env)
        elapsed = time.monotonic() - step_start
        if result.returncode != 0:
            print(f"FAILED [{index}/{len(steps)}] {step.label} (exit {result.returncode}, {elapsed:.1f}s)")
            return result.returncode
        print(f"    ok ({elapsed:.1f}s)")

    total_elapsed = time.monotonic() - total_start
    if not args.dry_run:
        print(f"All {len(steps)} verification step(s) PASSED in {total_elapsed:.1f}s.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
