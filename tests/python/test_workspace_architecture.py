"""Protect package graph boundaries independently of the current host platform."""

import importlib.util
from pathlib import Path
import unittest
import tempfile
import shutil


ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("check_workspace", ROOT / "scripts/checks/check_workspace.py")
checker = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(checker)


def graph_fixture():
    names = ("eqntide", "eqntide-editor", "eqntide-bridge", "eqntide-cli", "eqntide-desktop")
    graph = {"workspace_members": list(names), "packages": [], "resolve": {"nodes": []}}
    for name in names:
        add_package(graph, name)
    for parent, children in (
        ("eqntide-editor", ["eqntide"]), ("eqntide-bridge", ["eqntide"]),
        ("eqntide-cli", ["eqntide", "eqntide-bridge"]),
        ("eqntide-desktop", ["eqntide", "eqntide-editor", "eqntide-bridge"]),
    ):
        for child in children:
            add_edge(graph, parent, child)
    return graph


def add_package(graph, name):
    graph["packages"].append({"id": name, "name": name})
    graph["resolve"]["nodes"].append({"id": name, "deps": []})


def add_edge(graph, parent, child, kind=None, target=None):
    node = next(node for node in graph["resolve"]["nodes"] if node["id"] == parent)
    node["deps"].append({"pkg": child, "dep_kinds": [{"kind": kind, "target": target}]})


class WorkspaceArchitectureTests(unittest.TestCase):
    def test_native_license_and_external_namesakes(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            for file in ("README.md", "NOTICE", "CONTRIBUTING.md", "deny.toml"):
                shutil.copyfile(ROOT / file, root / file)
            manifest = root / "Cargo.toml"
            manifest.write_text("[package]\nlicense.workspace = true\n")
            graph = graph_fixture()
            for package in graph["packages"]:
                package.update(license=checker.NATIVE_LICENSE, manifest_path=str(manifest))
            self.assertEqual(checker.check_licenses(graph, root), [])
            manifest.write_text('[package]\nlicense = "GPL-3.0-or-later"\n')
            self.assertTrue(checker.check_licenses(graph, root))
            manifest.write_text("[package]\nlicense.workspace = true\n")
            graph["packages"].append({"id": "registry#eqntide@0.1", "name": "eqntide"})
            self.assertIn("registry#eqntide", checker.check_licenses(graph, root)[0])
            graph["packages"].pop()
            with (root / "README.md").open("a") as stream:
                stream.write("**Source code:** [MIT License](LICENSE)")
            self.assertIn("README.md", checker.check_licenses(graph, root)[0])
            policy = root / "deny.toml"
            policy.write_text(policy.read_text().replace('allow = [', 'allow = ["GPL-3.0-or-later",', 1))
            self.assertIn("GPL exceptions", checker.check_licenses(graph, root)[0])

    def test_product_graph_accepts_adapters_only_in_their_owners(self):
        graph = graph_fixture()
        for name, parent in (("clap", "eqntide-cli"), ("tiny_http", "eqntide-bridge"), ("eframe", "eqntide-desktop")):
            add_package(graph, name)
            add_edge(graph, parent, name)
        self.assertEqual(checker.check_metadata(graph), [])

    def test_reverse_workspace_edges_are_rejected(self):
        for parent, child in (("eqntide", "eqntide-bridge"), ("eqntide-editor", "eqntide-cli"), ("eqntide-bridge", "eqntide-desktop")):
            with self.subTest(parent=parent, child=child):
                graph = graph_fixture()
                add_edge(graph, parent, child)
                self.assertTrue(any(f"{parent} -> {child}" in issue for issue in checker.check_metadata(graph)))

    def test_an_indirect_application_edge_reports_the_full_path(self):
        graph = graph_fixture()
        add_package(graph, "helper")
        add_edge(graph, "eqntide-editor", "helper")
        add_edge(graph, "helper", "eqntide-cli")
        self.assertIn("Forbidden workspace dependency: eqntide-editor -> helper -> eqntide-cli", checker.check_metadata(graph))

    def test_adapter_dependencies_are_rejected_directly_and_transitively(self):
        for adapter in ("clap", "clap_builder", "tiny_http", "egui-winit", "wgpu-core", "softbuffer"):
            with self.subTest(adapter=adapter):
                graph = graph_fixture()
                add_package(graph, "helper")
                add_package(graph, adapter)
                add_edge(graph, "eqntide", "helper")
                add_edge(graph, "helper", adapter)
                self.assertIn(f"Application adapter in headless library: eqntide-editor -> eqntide -> helper -> {adapter}", checker.check_metadata(graph))

    def test_target_specific_build_dependencies_cannot_hide_from_the_check(self):
        for target in ('cfg(windows)', 'cfg(target_os = "linux")'):
            with self.subTest(target=target):
                graph = graph_fixture()
                add_package(graph, "tiny_http")
                add_edge(graph, "eqntide", "tiny_http", kind="build", target=target)
                self.assertTrue(any("eqntide -> tiny_http" in issue for issue in checker.check_metadata(graph)))

    def test_dev_only_edges_do_not_affect_production_boundaries(self):
        graph = graph_fixture()
        add_package(graph, "clap")
        add_edge(graph, "eqntide", "clap", kind="dev")
        add_edge(graph, "eqntide-editor", "eqntide-cli", kind="dev")
        self.assertEqual(checker.check_metadata(graph), [])

    def test_mixed_dev_and_normal_kinds_still_enforce_the_normal_edge(self):
        graph = graph_fixture()
        add_package(graph, "clap")
        add_edge(graph, "eqntide", "clap", kind="dev")
        graph["resolve"]["nodes"][0]["deps"][-1]["dep_kinds"].append({"kind": None, "target": None})
        self.assertTrue(any("eqntide -> clap" in issue for issue in checker.check_metadata(graph)))

    def test_cycles_and_incomplete_metadata_fail_cleanly(self):
        graph = graph_fixture()
        add_edge(graph, "eqntide", "eqntide")
        self.assertTrue(any("Cyclic production dependency" in issue for issue in checker.check_metadata(graph)))
        graph["resolve"] = None
        self.assertTrue(checker.check_metadata(graph))

    def test_new_packages_require_an_explicit_architecture_rule(self):
        graph = graph_fixture()
        add_package(graph, "extra")
        graph["workspace_members"].append("extra")
        self.assertIn("No architecture rule is declared for workspace package: extra", checker.check_metadata(graph))


if __name__ == "__main__":
    unittest.main()
