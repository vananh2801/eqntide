"""Catalog parity, generated VBA fidelity, and Office/WPS sync regression tests."""

import importlib.util
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("sync_addin_locales", ROOT / "scripts/sync_addin_locales.py")
SYNC = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(SYNC)


def decode_vba_expressions(expressions):
    """Independently decode the encoder's ASCII literals and UTF-16 ChrW$ units."""
    units = bytearray()
    token_pattern = re.compile(r'"((?:[^"]|"")*)"|ChrW\$\(&H([0-9A-F]{4})\)')
    for expression in expressions:
        position = 0
        for match in token_pattern.finditer(expression):
            separator = expression[position:match.start()]
            if separator not in ("", " & "):
                raise AssertionError("Invalid VBA expression: " + expression)
            if match[1] is not None:
                literal = match[1].replace('""', '"')
                units.extend(literal.encode("utf-16-le"))
            else:
                units.extend(int(match[2], 16).to_bytes(2, "little"))
            position = match.end()
        if position != len(expression):
            raise AssertionError("Undecoded VBA expression: " + expression)
    return units.decode("utf-16-le", errors="surrogatepass")


class AddinLocaleTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.catalogs = SYNC.load_catalogs(ROOT)

    def make_fixture(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        for relative in ["locales/manifest.json", "scripts/sync_addin_locales.py"] + [
            "locales/" + lang + "/" + name
            for lang in self.catalogs
            for name in ("addin.json", "desktop.json")
        ]:
            destination = root / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / relative, destination)
        for host in ("word", "powerpoint"):
            path = root / SYNC.TARGETS[host]
            path.parent.mkdir(parents=True)
            path.write_bytes(
                b'Attribute VB_Name = "EqnTide"\r\n'
                + SYNC.BEGIN_MARKER.encode() + b"\r\n' stale\r\n"
                + SYNC.END_MARKER.encode() + b"\r\n' Keep this suffix\r\n"
            )
        return root

    def run_sync(self, root, *arguments):
        return subprocess.run(
            [sys.executable, str(root / "scripts/sync_addin_locales.py"), *arguments],
            capture_output=True, text=True, encoding="utf-8", check=False,
        )

    def test_real_catalog_parity_and_format(self):
        self.assertEqual(set(self.catalogs), {"en", "vi", "ru"})
        expected_keys = {
            "ribbon.group.equations", "ribbon.group.tools", "ribbon.group.tikz",
            "ribbon.insert_tikz.screentip", "ribbon.edit_tikz.screentip", "ribbon.toggle_tikz.screentip",
            "status.converting", "status.scanning",
            "progress.replacing_with_latex", "progress.inserting",
        }
        for name in SYNC.BUTTONS:
            expected_keys.add("ribbon." + name + ".label")
            variants = {
                "insert": ("document", "powerpoint", "wps_slides"),
                "edit": ("document", "slides"),
                "toggle": ("document", "powerpoint", "wps_slides"),
                "batch": ("document", "slides"),
                "insert_tikz": ("document", "slides"),
                "edit_tikz": ("document", "slides"),
                "toggle_tikz": ("document", "slides"),
            }[name]
            expected_keys.update("ribbon." + name + ".supertip." + variant for variant in variants)
        for lang, sections in self.catalogs.items():
            self.assertEqual(set(sections["addin"]), expected_keys)
            path = ROOT / "locales" / lang / "addin.json"
            self.assertEqual(
                path.read_text(encoding="utf-8"),
                json.dumps(sections["addin"], ensure_ascii=False, sort_keys=True, indent=2) + "\n",
            )
            for section, entries in sections.items():
                reference = self.catalogs["en"][section]
                self.assertEqual(entries.keys(), reference.keys())
                for key, value in entries.items():
                    self.assertEqual(SYNC.placeholders(value), SYNC.placeholders(reference[key]))

    def test_localized_toggle_references(self):
        for lang, label in (("vi", "Chuyển đổi LaTeX"), ("ru", "Преобразовать LaTeX")):
            dialogs = self.catalogs[lang]["dialogs"]
            self.assertEqual(self.catalogs[lang]["addin"]["ribbon.toggle.label"], label)
            for variant in ("document", "slides"):
                self.assertIn(label, dialogs["addin_dialog.edit_select_single_equation_" + variant])
            self.assertFalse(any("Toggle LaTeX" in value for value in dialogs.values()))

    def test_vba_encoder_round_trip(self):
        for lang in ("vi", "ru"):
            for section in self.catalogs[lang].values():
                for key, value in section.items():
                    with self.subTest(lang=lang, key=key):
                        expressions = SYNC.encode_vba_string(value)
                        self.assertEqual(decode_vba_expressions(expressions), value)
                        for expression in expressions:
                            self.assertTrue(expression.isascii())
                            self.assertLessEqual(len("            res = res & " + expression), 204)
                            self.assertNotIn("\n", expression)
                            self.assertFalse(expression.endswith(" _"))
        for value in ('', '"quoted" & slash\\', 'line\r\n\t\x00', '😀𝛼', 'Ж"ề😀' * 2000):
            self.assertEqual(decode_vba_expressions(SYNC.encode_vba_string(value)), value)

    def test_vba_blocks_resolve_every_value(self):
        for host in ("word", "powerpoint"):
            block = SYNC.render_vba_i18n_block(host)
            self.assertTrue(block.isascii())
            self.assertTrue(block.startswith(SYNC.BEGIN_MARKER + "\n"))
            self.assertTrue(block.endswith(SYNC.END_MARKER + "\n"))
            self.assertIn("Private Function LookupAddinText(ByVal lang As String, ByVal key As String) As String", block)
            self.assertIn("Case Else\n            LookupAddinText = LookupAddinText_en(key)", block)
            self.assertTrue(all(len(line) <= 204 for line in block.splitlines()))
            self.assertNotRegex(block, r" _\r?\n")
            expected = SYNC.resolve_catalog(host, self.catalogs)
            for lang, entries in expected.items():
                procedure = block.split("Private Function LookupAddinText_" + lang + "(")[1].split("End Function")[0]
                actual = {}
                for match in re.finditer(r'        Case "([^"]+)"\n(.*?)(?=        Case |    End Select)', procedure, re.S):
                    expressions = re.findall(r"            res = res & (.*)", match[2])
                    actual[match[1]] = decode_vba_expressions(expressions)
                self.assertEqual(actual, entries)
                if host == "powerpoint":
                    self.assertIn("PowerPoint", entries["dialog.omml_unsupported_in_slides"])
                    self.assertNotIn("{host}", entries["dialog.omml_unsupported_in_slides"])

    def test_host_resolved_keys_and_english_supertips(self):
        for host in SYNC.TARGETS:
            entries = SYNC.resolve_catalog(host, self.catalogs)["en"]
            group = "EqnTideEqGroup" if host in ("word", "powerpoint") else "GroupEquation"
            self.assertEqual(entries["ribbon." + group + ".label"], "Equations")
            tikz_group = "EqnTideTikzGroup" if host in ("word", "powerpoint") else "GroupTikz"
            vietnamese = SYNC.resolve_catalog(host, self.catalogs)["vi"]
            self.assertEqual(vietnamese[f"ribbon.{tikz_group}.label"], "TikZ")
            self.assertEqual(vietnamese["ribbon.btnInsertTikz.label"], "Chèn hình TikZ")
            for language, label in (("en", "Edit TikZ Image"), ("vi", "Sửa hình TikZ"), ("ru", "Изменить TikZ")):
                localized = SYNC.resolve_catalog(host, self.catalogs)[language]
                self.assertEqual(localized["ribbon.btnEditTikz.label"], label)
                self.assertEqual(localized["ribbon.btnEditTikz.screentip"], label)
                variant = "document" if host in ("word", "wps-docs") else "slides"
                self.assertEqual(localized["ribbon.btnEditTikz.supertip"],
                                 self.catalogs[language]["addin"][f"ribbon.edit_tikz.supertip.{variant}"])
            self.assertEqual(vietnamese["ribbon.btnToggleTikz.screentip"], "Chuyển đổi TikZ")
            self.assertIn("mã nguồn", vietnamese["ribbon.btnToggleTikz.supertip"])
            source = {
                "word": "addins/shared/customui.py",
                "powerpoint": "addins/shared/customui.py",
                "wps-docs": "addins/wps-docs/ribbon.xml",
                "wps-slides": "addins/wps-slides/ribbon.xml",
            }[host]
            source_text = (ROOT / source).read_text(encoding="utf-8")
            for control_id in SYNC.BUTTONS.values():
                # Accept static XML or Wave 2's translated callbacks.
                match = re.search(r'id="' + control_id + r'"[^\n]*supertip="([^"]+)"', source_text)
                if match:
                    self.assertEqual(entries["ribbon." + control_id + ".supertip"], match[1])
                self.assertEqual(entries["ribbon." + control_id + ".label"], entries["ribbon." + control_id + ".screentip"])
            self.assertEqual("status.scanning" in entries, host == "word")
            self.assertEqual("progress.inserting" in entries, host == "wps-docs")

    def test_dialog_codes_are_scoped_to_each_host_for_every_language(self):
        document_only = {"no_active_document"}
        slides_only = {"no_active_slide", "omml_unsupported_in_slides"}
        for host in SYNC.TARGETS:
            excluded = slides_only if host in ("word", "wps-docs") else document_only
            for lang, entries in SYNC.resolve_catalog(host, self.catalogs).items():
                with self.subTest(host=host, lang=lang):
                    actual = {key.removeprefix("dialog.") for key in entries if key.startswith("dialog.")}
                    self.assertEqual(actual, set(SYNC.DIALOG_CODES) - excluded)

    def test_repository_targets_pass_check(self):
        checked = self.run_sync(ROOT, "--check")
        self.assertEqual(checked.returncode, 0, checked.stderr)

    def test_generation_and_drift_detection(self):
        root = self.make_fixture()
        self.assertNotEqual(self.run_sync(root, "--check").returncode, 0)
        generated = self.run_sync(root)
        self.assertEqual(generated.returncode, 0, generated.stderr)
        self.assertEqual(self.run_sync(root, "--check").returncode, 0)
        snapshot = {host: (root / relative).read_bytes() for host, relative in SYNC.TARGETS.items()}
        self.assertEqual(self.run_sync(root).returncode, 0)
        for host, relative in SYNC.TARGETS.items():
            path = root / relative
            self.assertEqual(path.read_bytes(), snapshot[host])
            if host in ("word", "powerpoint"):
                self.assertTrue(snapshot[host].startswith(b'Attribute VB_Name = "EqnTide"\r\n'))
                self.assertTrue(snapshot[host].endswith(b"' Keep this suffix\r\n"))
                self.assertNotIn(b"\n", snapshot[host].replace(b"\r\n", b""))
                path.write_bytes(snapshot[host].replace(b"Insert Equation", b"Stale Equation", 1))
            else:
                path.write_bytes(snapshot[host] + b"// drift\n")
            checked = self.run_sync(root, "--check")
            self.assertNotEqual(checked.returncode, 0)
            self.assertIn(relative, checked.stderr.replace("\\", "/"))
            self.assertEqual(self.run_sync(root).returncode, 0)
        for host in ("wps-docs", "wps-slides"):
            path = root / SYNC.TARGETS[host]
            crlf_bytes = path.read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
            path.write_bytes(crlf_bytes)
            self.assertEqual(self.run_sync(root, "--check").returncode, 0)
        (root / SYNC.TARGETS["wps-docs"]).unlink()
        self.assertNotEqual(self.run_sync(root, "--check").returncode, 0)

    def test_unwired_and_selected_targets(self):
        root = self.make_fixture()
        for host in ("word", "powerpoint"):
            (root / SYNC.TARGETS[host]).write_text("' unwired\n", encoding="utf-8")
        result = self.run_sync(root)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Skipped", result.stdout)
        checked = self.run_sync(root, "--check")
        self.assertNotEqual(checked.returncode, 0)
        self.assertIn("missing VBA generation markers", checked.stderr)
        self.assertEqual(self.run_sync(root, "--check", "--targets", "wps-docs", SYNC.TARGETS["wps-slides"]).returncode, 0)
        self.assertNotEqual(self.run_sync(root, "--targets", "word").returncode, 0)
        self.assertNotEqual(self.run_sync(root, "--targets", "typo").returncode, 0)

    def test_malformed_markers_fail_without_partial_writes(self):
        for marker_text in (
            SYNC.BEGIN_MARKER,
            SYNC.END_MARKER + "\n" + SYNC.BEGIN_MARKER,
            SYNC.BEGIN_MARKER + "\n" + SYNC.BEGIN_MARKER + "\n" + SYNC.END_MARKER,
        ):
            root = self.make_fixture()
            path = root / SYNC.TARGETS["word"]
            path.write_text(marker_text, encoding="utf-8")
            self.assertNotEqual(self.run_sync(root).returncode, 0)
            self.assertFalse((root / SYNC.TARGETS["wps-docs"]).exists())

    def test_validation_rejects_catalog_and_dialog_drift(self):
        for filename, key, replacement, diagnostic in (
            ("addin.json", "status.scanning", None, "key parity"),
            ("addin.json", "status.converting", "{done}", "placeholder parity"),
            ("desktop.json", "addin_dialog.omml_unsupported_in_slides", "No host", "placeholder parity"),
            ("desktop.json", "addin_dialog.found", None, "key parity"),
            ("addin.json", "status.scanning", "{broken", "failed"),
            ("addin.json", "status.scanning", "", "empty"),
        ):
            root = self.make_fixture()
            path = root / "locales/vi" / filename
            catalog = json.loads(path.read_text(encoding="utf-8"))
            if replacement is None:
                del catalog[key]
            else:
                catalog[key] = replacement
            path.write_text(json.dumps(catalog, ensure_ascii=False), encoding="utf-8")
            result = self.run_sync(root)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(diagnostic, result.stderr)
            self.assertFalse((root / SYNC.TARGETS["wps-docs"]).exists())

    @unittest.skipUnless(shutil.which("node"), "Node.js is needed to execute generated JS")
    def test_generated_wps_javascript_runtime(self):
        root = self.make_fixture()
        for host in ("wps-docs", "wps-slides"):
            script = root / (host + ".js")
            script.write_text(SYNC.render_wps_i18n_js(host), encoding="utf-8")
            harness = r"""
const assert = require("assert");
const vm = require("vm");
const fs = require("fs");
const source = fs.readFileSync(process.argv[1], "utf8");
const paths = fs.readFileSync(process.argv[2], "utf8");
function context(extra) {
  const modules = ["state"];
  const ctx = Object.assign({
    EqnTideModules: {register: function(name, previous) {
      assert.equal(previous, modules[modules.length - 1]);
      modules.push(name);
    }}
  }, extra || {});
  vm.createContext(ctx);
  vm.runInContext(paths, ctx);
  vm.runInContext(source, ctx);
  assert.deepEqual(modules, ["state", "data_paths", "i18n"]);
  return ctx;
}
let ctx = context({window: {EQNTIDE_UI_LANGUAGE: "vi"}});
assert.equal(ctx.getEqnTideLanguage(), "vi");
assert.equal(ctx.hostGetLabel({Id: "btnToggleLatex"}), "Chuyển đổi LaTeX");
assert.equal(ctx.hostGetLabel(null), "");
assert.equal(ctx.tAddin("missing", "fallback"), "fallback");
assert.equal(ctx.tAddin("toString", "safe"), "safe");
assert.equal(ctx.normalizeEqnTideLanguage(" RU\n"), "ru");
assert.equal(ctx.normalizeEqnTideLanguage("unknown"), "en");
delete ctx.EQNTIDE_I18N_CATALOG.vi["ribbon.btnInsertEquation.label"];
assert.equal(ctx.hostGetLabel({Id: "btnInsertEquation"}), "Insert Equation");
ctx.window.EQNTIDE_UI_LANGUAGE = "ru";
assert.equal(ctx.getEqnTideLanguage(), "vi");
assert.equal(ctx.getEqnTideLanguage(true), "ru");
for (const fixture of [
  {platform: "Linux", home: "/home/user", temp: "/tmp", path: "/home/user/.local/share/eqntide/ui.language"},
  {platform: "Win32", home: "C:\\Users\\user", temp: "C:\\Users\\user\\AppData\\Local\\Temp", path: "C:\\Users\\user\\AppData\\Local\\eqntide\\EqnTide\\data\\ui.language"},
  {platform: "Win32", home: "C:\\Users\\user", temp: "", path: "C:\\Users\\user\\AppData\\Local\\eqntide\\EqnTide\\data\\ui.language"}
]) {
  let language = "ru";
  ctx = context({
    navigator: {platform: fixture.platform},
    window: {EQNTIDE_UI_LANGUAGE: "en"},
    wps: {
      Env: {GetHomePath: () => fixture.home, GetTempPath: () => fixture.temp},
      FileSystem: {ReadFile: function(path) {
        if (path !== fixture.path) throw new Error("absent");
        return language;
      }}
    }
  });
  assert.equal(ctx.getEqnTideLanguage(), "ru");
  language = "vi";
  assert.equal(ctx.getEqnTideLanguage(), "ru");
  assert.equal(ctx.getEqnTideLanguage(true), "vi");
}
"""
            paths = ROOT / "addins" / host / "scripts/data_paths.js"
            result = subprocess.run(
                ["node", "-e", harness, str(script), str(paths)],
                capture_output=True, text=True, encoding="utf-8", check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
