"""Validate the Mac add-ins in disposable profiles without opening Office."""
import base64
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import uuid
import xml.etree.ElementTree as ET
import zipfile

import olefile
from oletools.olevba import decompress_stream

ROOT = Path(__file__).resolve().parents[2]
MAC = ROOT / "addins/macos"
sys.path.insert(0, str(MAC))
sys.path.insert(0, str(ROOT / "scripts/packaging"))
import office_bridge as bridge
import package_native as pack


class OfficeMacTests(unittest.TestCase):
    def test_mac_templates_embed_host_sources_and_ribbon_callbacks(self):
        for host, extension, part in (("Word", "dotm", "word"), ("PowerPoint", "ppam", "ppt")):
            with self.subTest(host=host), zipfile.ZipFile(MAC / f"EqnTide.{extension}") as package:
                ribbon = ET.fromstring(package.read("customUI/customUI14.xml"))
                with olefile.OleFileIO(BytesIO(package.read(f"{part}/vbaProject.bin"))) as ole:
                    source = decompress_stream(ole.openstream("VBA/EqnTideMacros").read()).decode("ascii")
                    events = decompress_stream(ole.openstream("VBA/EqnTideEvents").read()).decode("ascii")
                expected = (MAC / "Common.bas").read_text() + (MAC / f"{host}.bas").read_text()
                self.assertEqual(source.replace("\r\n", "\n"), expected)
                self.assertIn("AppleScriptTask(", source)
                for forbidden in ("CreateObject(", "kernel32", "user32", "MSXML", "WScript"):
                    self.assertNotIn(forbidden, source)
                buttons = ribbon.findall(".//{*}button")
                self.assertEqual(len(buttons), 4)
                for button in buttons:
                    self.assertIn(f"Public Sub {button.attrib['onAction']}(", source)
                self.assertIn('Bridge("cancel", mSession)', source)
                self.assertIn('Bridge("ack", mSession)', source)
                self.assertIn('kind = "delimited"', source)
                self.assertNotIn("LatexBody(", source)
                if part == "word":
                    self.assertIn("EqnTideMacros.HandleWindowBeforeDoubleClick Sel, Cancel", events)
                    self.check_word_double_click(source)
                    self.assertRegex(source, r"Sub RibbonEditEquation\([^\n]+\s+EditEquationMacro\s+End Sub")
                    self.assertRegex(source, r'Sub EditEquationMacro\(\)\s+RunAction "edit"\s+End Sub')
                    self.assertIn("Set target = target.OMaths(1).Range.Duplicate", source)
                    self.assertLess(source.index("If Not (ActiveDocument Is doc)"), source.index(".Remove"))
                    self.assertIn("target.FormattedText = saved.FormattedText", source)
                else:
                    self.assertNotIn("Application.OnTime", source)
                    self.assertNotIn(".App = Application", source)
                    self.assertIn("ParagraphFormat.Bullet.Visible <> 0 Then GoTo Unsupported", source)
                    self.assertLess(source.index("If staged.AlternativeText <>"), source.index("source.Delete"))
                    self.assertIn("If Not staged Is Nothing Then staged.Delete", source)

    def check_word_double_click(self, source):
        self.assertRegex(source, r"Sub AutoExec\(\)\s+ConnectEvents")
        self.assertRegex(source, r"Sub RibbonOnLoad\([^\n]+\s+ConnectEvents")
        self.assertIn("Set events.App = Application", source)
        handler = source.split("Public Sub HandleWindowBeforeDoubleClick(", 1)[1].split("End Sub", 1)[0]
        schedule = handler.index('Application.OnTime When:=Now, Name:="EqnTideMacros.EditClickedEquation"')
        for guard in ("Cancel Or mBusy", "Not mPendingRange Is Nothing", "target.OMaths.Count <> 0",
                      "target.InlineShapes.Count <> 1", "Not EquationShapeXml(picture, xml)"):
            self.assertIn(guard + " Then Exit Sub", handler[:schedule])
        self.assertLess(schedule, handler.index("Cancel = True"))
        self.assertNotIn("EditEquationMacro", handler)
        deferred = source.split("Public Sub EditClickedEquation()", 1)[1].split("End Sub", 1)[0]
        for guard in ("ActiveDocument Is clicked.Document", "current.Start <> clicked.Start",
                      "SameWordSource(xml, current.WordOpenXML)"):
            self.assertLess(deferred.index(guard), deferred.index("EditEquationMacro"))
        self.assertIn("If Not SameWordSource(payload, target.WordOpenXML) Then GoTo Changed", source)
        self.assertIn('expected = Bridge("signature", "", 12, original)', source)
        self.assertIn('If Not EquationShapeXml(target.InlineShapes(1), payload) Then GoTo Unsupported', source)
        self.assertIn('kind = "flat_opc_mathtype"', source)
        detector = source.split("Private Function HasEquationEmf(", 1)[1].split("End Function", 1)[0]
        self.assertIn('".emf"""', detector)
        self.assertIn("<pkg:binaryData>", detector)
        # Only complete six-bit groups are independent of neighboring bytes.
        for offset in range(3):
            payload = bytes(offset) + b"AppsMFCC"
            marker = base64.b64encode(payload).decode()[(offset * 8 + 5) // 6:len(payload) * 8 // 6]
            self.assertIn(f'InStr(encoded, "{marker}")', detector)

    def test_word_signature_ignores_renumbering_but_checks_math_and_related_bytes(self):
        source = """<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage"
            xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
            xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
          <pkg:part pkg:name="/word/document.xml"><pkg:xmlData>
            <w:document><w:body><w:p w:rsidR="AA" w:rsidP="BB">
              <m:oMath><m:r><m:t>x</m:t></m:r></m:oMath><w:drawing r:embed="rId1"/>
            </w:p></w:body></w:document>
          </pkg:xmlData></pkg:part>
          <pkg:part pkg:name="/word/_rels/document.xml.rels"><pkg:xmlData>
            <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
              <Relationship Id="rId1" Target="media/pic.emf" Type="image"/>
            </Relationships>
          </pkg:xmlData></pkg:part>
          <pkg:part pkg:name="/word/media/pic.emf" pkg:contentType="image/x-emf">
            <pkg:binaryData>QUJD</pkg:binaryData>
          </pkg:part></pkg:package>"""
        with patch.object(bridge, "request") as request:
            signature = bridge.dispatch("word", "signature\t\t12\t" + source)
            request.assert_not_called()
        self.assertEqual(len(signature), 64)
        renumbered = source.replace("rId1", "rId9").replace("AA", "CC").replace("BB", "DD")
        renumbered = renumbered.replace("pic.emf", "pic2.emf").replace("QUJD", "QU\nJD")
        self.assertEqual(signature, bridge.word_source_signature(renumbered))
        for old, new in ((">x<", ">y<"), ("QUJD", "QUJE"), ('Type="image"', 'Type="object"')):
            self.assertNotEqual(signature, bridge.word_source_signature(source.replace(old, new)))
        with self.assertRaises(KeyError):
            bridge.word_source_signature(source.replace('Target="media/pic.emf"', 'Target="missing"'))
        with self.assertRaises(KeyError):
            bridge.word_source_signature(source.replace('r:embed="rId1"', 'r:embed="rId9"'))

    def test_word_picture_edit_requests_mathtype_and_cancels_undecodable_input(self):
        session = str(uuid.uuid4())
        message = "edit\tflat_opc_mathtype\t14\t<package/>"
        with patch.object(bridge, "request") as request:
            request.return_value = {"session_id": session, "mathml": "<math/>"}
            self.assertEqual(bridge.dispatch("word", message), "session\t" + session)
            route, body = request.call_args.args
            self.assertEqual((route, body["format"], body["target_mode"], body["data"]),
                             ("/session/open", "flat_opc_mathtype", "mathtype", "<package/>"))
            request.return_value = {"session_id": session}
            with self.assertRaisesRegex(ValueError, "could not decode"):
                bridge.dispatch("word", message)
            request.assert_called_with(f"/session/{session}/cancel", {})
            request.reset_mock()
            with self.assertRaisesRegex(ValueError, "Unsupported"):
                bridge.dispatch("powerpoint", message)
            request.assert_not_called()

    def test_toggle_sends_one_complete_expression_with_escaped_dollars(self):
        for host, output in (("word", "flat_opc_omml"), ("powerpoint", "picture")):
            for left, right in (("$", "$"), ("$$", "$$"), (r"\(", r"\)"), (r"\[", r"\]")):
                latex = r"p+\$5+\$"
                raw = left + latex + right
                scan = {"matches": [{"raw": raw, "latex": latex}]}
                with (self.subTest(host=host, raw=raw),
                      patch.object(bridge, "request", side_effect=[scan, {}]) as request,
                      patch.object(bridge, "ready", return_value="converted")):
                    reply = bridge.dispatch(host, f"toggle\tdelimited\t12\t {raw} ")
                    self.assertEqual(reply, "converted")
                    self.assertEqual(request.call_args_list[0].args, ("/analyze/latex", {"text": raw, "mode": "delimited"}))
                    route, body = request.call_args.args
                    self.assertEqual((route, body["from"], body["to"], body["data"]),
                                     ("/convert/snippet", "latex", output, latex))

    def test_multiline_display_uses_scanner_break_rules_for_office_line_endings(self):
        for linebreak in ("\r", "\r\n", "\n", "\v"):
            raw = "$$x+\ny$$"
            scan = {"matches": [{"raw": raw, "latex": "x+\ny"}]}
            with self.subTest(linebreak=linebreak), patch.object(bridge, "request", return_value=scan) as request:
                self.assertEqual(bridge.selected_latex("$$x+" + linebreak + "y$$"), "x+\ny")
                request.assert_called_once_with("/analyze/latex", {"text": raw, "mode": "delimited"})
        with patch.object(bridge, "request", return_value={"matches": []}):
            for raw in ("$x+\ry$", "$$x\r\ry$$"):
                with self.assertRaisesRegex(ValueError, "one delimited"):
                    bridge.selected_latex(raw)

    def test_toggle_rejects_partial_multiple_or_unclosed_expressions_before_conversion(self):
        first = {"raw": "$x$", "latex": "x"}
        for raw, matches in (("$x$ and $y$", [first, {"raw": "$y$", "latex": "y"}]),
                             ("text $x$", [first]), (r"$x\$", []),
                             (r"$$x\\$y$$", [{"raw": r"$$x\\$y$$", "latex": r"x\\$y"}])):
            with self.subTest(raw=raw), patch.object(bridge, "request", return_value={"matches": matches}) as request:
                with self.assertRaisesRegex(ValueError, "one delimited"):
                    bridge.dispatch("word", "toggle\tdelimited\t12\t" + raw)
                request.assert_called_once_with("/analyze/latex", {"text": raw, "mode": "delimited"})

    def test_toggle_escapes_literal_dollars_once_on_return_to_text(self):
        latex = r"x+$5+\$+\\$+\\\$"
        expected = "text\t" + r"$x+\$5+\$+\\\$+\\\$$"
        with patch.object(bridge, "request", return_value={"result": latex}):
            self.assertEqual(bridge.dispatch("word", "toggle\tflat_opc\t12\t<xml/>"), expected)
        metadata = "EqnTide:" + json.dumps({"latex": latex})
        self.assertEqual(bridge.dispatch("powerpoint", "toggle\tmetadata\t12\t" + metadata), expected)

    @unittest.skipIf(sys.platform == "win32", "Unix interpreter lookup")
    def test_macos_python_finds_homebrew_with_restricted_path_after_upgrade(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            launcher = root / "launcher.sh"
            source = (ROOT / "scripts/install/macos-python.sh").read_text()
            launcher.write_text(source.replace("/opt/homebrew", str(root)))
            (root / "bin").mkdir()
            python = root / "bin/python3"
            for version in ("old", "new"):
                target = root / version
                target.write_text(f'#!/bin/sh\n[ "$2" = "-c" ] && exit 0\necho "{version} $@"\n')
                target.chmod(0o755)
                python.unlink(missing_ok=True)
                python.symlink_to(target)
                output = subprocess.check_output(["/bin/sh", launcher, "script with spaces.py", "word"],
                                                 text=True, env={"PATH": "/usr/bin:/bin:/usr/sbin:/sbin"})
                self.assertEqual(output.strip(), f"{version} -I script with spaces.py word")

    @unittest.skipIf(sys.platform == "win32", "Unix packaging scripts")
    def test_packaged_install_refresh_and_uninstall_are_scoped(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = root / "Office user's home"
            home.mkdir()
            binaries = root / "bin"
            binaries.mkdir()
            for name in ("eqntide-cli", "eqntide-desktop"):
                (binaries / name).write_text('#!/bin/sh\ntest "$1" = "--version"\n')
                (binaries / name).chmod(0o755)
            uname = binaries / "uname"
            uname.write_text("#!/bin/sh\necho Darwin\n")
            uname.chmod(0o755)
            launchctl = binaries / "launchctl"
            launchctl.write_text('#!/bin/sh\necho "$1" >> "$HOME/launchctl.log"\n')
            launchctl.chmod(0o755)
            env = dict(os.environ, HOME=str(home), PATH=f"{binaries}:{os.environ['PATH']}")
            env.pop("EQNTIDE_CLI_BIN", None)
            env.pop("EQNTIDE_DESKTOP_BIN", None)
            stage = root / "stage"
            stage.mkdir()
            pack.populate(stage, binaries, False)
            pack.stage_macos_bundle(stage)
            scripts = stage / "EqnTide.app/Contents/Resources/scripts"

            self.assertEqual((scripts.parent / "addins/macos/README.md").read_bytes(), (MAC / "README.md").read_bytes())

            def run(*args):
                subprocess.run(["bash", scripts / "install-addin.sh", *args], check=True, env=env,
                               capture_output=True, timeout=30)

            startup = home / "Library/Group Containers/UBF8T346G9.Office/User Content.localized/Startup.localized"
            word = startup / "Word/EqnTide.dotm"
            ppt = startup / "PowerPoint/EqnTide.ppam"
            wps = home / "Library/Application Support/Kingsoft/wps/jsaddons/EqnTide/main.js"
            run("--office")
            self.assertFalse(wps.exists())
            self.assertEqual(word.read_bytes(), (MAC / word.name).read_bytes())
            self.assertEqual(ppt.read_bytes(), (MAC / ppt.name).read_bytes())
            for bundle in ("com.microsoft.Word", "com.microsoft.Powerpoint"):
                app = home / "Library/Application Scripts" / bundle
                self.assertEqual((app / "EqnTideBridge.py").read_bytes(), (MAC / "office_bridge.py").read_bytes())
                script = app / "EqnTide.applescript"
                self.assertNotIn("@COMMAND@", script.read_text())
                self.assertNotIn(sys.executable, script.read_text())
                self.assertIn("EqnTidePython.sh", script.read_text())
                launcher = app / "EqnTidePython.sh"
                self.assertEqual(launcher.read_bytes(), (scripts / "macos-python.sh").read_bytes())
                output = subprocess.check_output(["/bin/sh", launcher, app / "EqnTideBridge.py", "word"],
                                                 input="invalid\t\t12\t", text=True, timeout=20)
                self.assertIn("Unsupported equation request", output)
                if sys.platform == "darwin":
                    # Run the actual installed helper with an invalid verb that cannot make an HTTP request.
                    check = script.read_text() + '\nreturn eqnRequest("invalid" & tab & tab & "12" & tab)\n'
                    output = subprocess.check_output(["osascript", "-"], input=check, text=True, timeout=20)
                    self.assertIn("Unsupported equation request", output)
            other = word.with_name("Unrelated.dotm")
            other.write_bytes(b"keep")
            word.write_bytes(b"previous")
            ppt.unlink()
            run("--wps", "--refresh-only")
            self.assertEqual(word.read_bytes(), b"previous")
            run("--refresh-only")
            self.assertEqual(word.read_bytes(), (MAC / word.name).read_bytes())
            self.assertFalse(ppt.exists())
            self.assertFalse(wps.exists())
            agent = home / "Library/LaunchAgents/com.eqntide.bridge.plist"
            calls = home / "launchctl.log"
            self.assertFalse(agent.exists() or calls.exists())
            cli = scripts.parents[1] / "MacOS/eqntide-cli"
            cli.write_text("#!/bin/sh\nexit 126\n")
            with self.assertRaises(subprocess.CalledProcessError) as blocked:
                subprocess.run(["bash", scripts / "install-bridge-service.sh"], check=True,
                               env=env, capture_output=True)
            self.assertIn(b"Privacy & Security", blocked.exception.stderr)
            self.assertFalse(agent.exists() or calls.exists())
            cli.write_bytes((binaries / "eqntide-cli").read_bytes())
            word.unlink()
            run()
            self.assertTrue(word.exists() and ppt.exists() and wps.exists() and agent.exists())
            self.assertIn("bootstrap", calls.read_text().splitlines())
            previous = calls.read_text()
            run("--refresh-only")
            self.assertEqual(calls.read_text(), previous)
            run("--office", "--uninstall")
            self.assertTrue(wps.exists())
            self.assertFalse(word.exists() or ppt.exists() or script.exists() or launcher.exists())
            self.assertTrue(agent.exists())
            run("--uninstall")
            self.assertFalse(wps.exists() or agent.exists())
            self.assertEqual(calls.read_text().splitlines()[-1], "bootout")
            run("--all")
            self.assertTrue(word.exists() and ppt.exists() and wps.exists() and agent.exists())
            run("--all", "--uninstall")
            self.assertFalse(word.exists() or ppt.exists() or wps.exists() or agent.exists())
            self.assertEqual(other.read_bytes(), b"keep")

    def test_transport_uses_fixed_loopback_auth_and_bounded_response(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(bridge, "DATA", Path(tmp)), patch.object(
                bridge.http.client, "HTTPConnection") as connection:
            token = "0123456789abcdef" * 4
            (Path(tmp) / "bridge.token").write_text(token + "\n")
            client = connection.return_value
            response = client.getresponse.return_value
            response.status = 200
            response.read.return_value = b'{"status":"ok"}'
            bridge.dispatch("word", "batch\t\t12\t")
            connection.assert_called_once_with("127.0.0.1", 17890, timeout=8)
            method, path, body, headers = client.request.call_args.args
            self.assertEqual((method, path, json.loads(body)), ("POST", "/window/show", {"tab": "batch"}))
            self.assertEqual(headers["X-EqnTide-Token"], token)
            response.read.assert_called_once_with(bridge.MAX_RESPONSE + 1)
            response.status = 302
            with self.assertRaisesRegex(ValueError, "302"):
                bridge.request("/window/show", {})
            self.assertEqual(client.close.call_count, 2)

    def test_session_matching_and_cancellation(self):
        session = str(uuid.uuid4())
        with patch.object(bridge, "request") as request:
            for host, mode in (("word", "omml"), ("powerpoint", "mathtype")):
                request.return_value = {"session_id": session}
                self.assertEqual(bridge.dispatch(host, "insert\tmathml\t14\t"), "session\t" + session)
                self.assertEqual(request.call_args.args[1]["target_mode"], mode)
                request.return_value = {"session_id": session, "status": "cancelled"}
                self.assertEqual(bridge.dispatch(host, f"wait\t{session}\t14\t"), "cancelled")
                with self.assertRaises(ValueError):
                    bridge.dispatch(host, f"wait\t{uuid.uuid4()}\t14\t")
                with self.assertRaises(ValueError):
                    bridge.dispatch(host, "ack\tbad-id\t14\t")

    @unittest.skipUnless(hasattr(os, "geteuid"), "Unix bridge fallback")
    def test_preview_fallback_is_private_and_cleanup_skips_live_or_unrelated_files(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(bridge, "CACHE", Path(tmp) / "cache"), \
                patch.object(bridge.tempfile, "gettempdir", return_value=tmp):
            root = Path(tmp)
            directory = root / f"eqntide-previews-{os.geteuid()}"
            directory.mkdir(mode=0o700)
            session = str(uuid.uuid4())
            preview = directory / f"eqntide_{session}.png"
            preview.write_bytes(b"\x89PNG\r\n\x1a\ntest")
            result = dict(target_mode="mathtype", mathml="<math/>", png_path=str(preview),
                          width_pt=18, height_pt=12)
            bridge.CACHE.mkdir()
            stale = bridge.CACHE / "tmpabcd1234.png"
            fresh = bridge.CACHE / "eqntide-abcd1234.png"
            other = bridge.CACHE / "other.png"
            link = bridge.CACHE / "tmpabcd0000.png"
            for path in (stale, other):
                path.write_bytes(b"old")
                os.utime(path, (0, 0))
            fresh.write_bytes(b"new")
            link.symlink_to(other)
            self.assertTrue(bridge.picture_reply(result, 12, session).startswith("picture\t"))
            self.assertFalse(stale.exists())
            self.assertTrue(fresh.exists() and other.exists() and link.is_symlink() and preview.exists())
            self.assertFalse(bridge.is_preview_directory(root / "eqntide-previews-unknown"))
            outside = root / "other" / directory.name
            outside.mkdir(mode=0o700, parents=True)
            self.assertFalse(bridge.is_preview_directory(outside))
            directory.chmod(0o755)
            self.assertFalse(bridge.is_preview_directory(directory))
            directory.chmod(0o700)
            preview.unlink()
            preview.symlink_to(other)
            with self.assertRaisesRegex(ValueError, "Unexpected preview"):
                bridge.picture_reply(result, 12, session)

    def test_office_pictures_are_embedded_from_private_cache(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(bridge, "DATA", Path(tmp)), patch.object(
                bridge, "CACHE", Path(tmp) / "cache"):
            preview = bridge.DATA / "previews" / f"eqntide_snippet_{uuid.uuid4()}.png"
            preview.parent.mkdir()
            preview.write_bytes(b"\x89PNG\r\n\x1a\ntest")
            result = dict(target_mode="mathtype", mathml="<math/>", png_path=str(preview),
                          latex="x", width_pt=18, height_pt=12)
            reply = bridge.picture_reply(result, 12, "")
            kind, path, _, _, metadata = reply.split("\t")
            self.assertEqual(kind, "picture")
            self.assertEqual(Path(path).parent, bridge.CACHE)
            self.assertTrue(Path(path).is_file())
            self.assertFalse(preview.exists())
            with patch.object(bridge, "request", return_value={"result": "x"}) as request:
                self.assertEqual(bridge.dispatch("powerpoint", "toggle\tmetadata\t12\t" + metadata), "text\t$x$")
                self.assertEqual(request.call_args.args[1]["data"], "<math/>")
            result["png_path"] = path
            with self.assertRaises(ValueError):
                bridge.picture_reply(result, 12, "")
