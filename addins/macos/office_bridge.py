"""Bounded, authenticated Office for Mac requests to the local EqnTide bridge."""
import http.client
import json
import math
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile
import time
import uuid
import xml.etree.ElementTree as ET

DATA = Path.home() / "Library/Application Support/com.eqntide.EqnTide"
CACHE = Path.home() / "Library/Containers/com.microsoft.Powerpoint/Data/Library/Caches/EqnTide"
MAX_INPUT = 6 * 1024 * 1024
MAX_RESPONSE = 16 * 1024 * 1024
# Capture pairs of backslashes so escaping a literal dollar preserves them.
UNESCAPED_DOLLAR = re.compile(r"(?<!\\)((?:\\\\)*)\$")


def request(route, body=None):
    token = (DATA / "bridge.token").read_text(encoding="ascii").strip()
    if not re.fullmatch(r"[!-~]{16,256}", token):
        raise ValueError("Invalid bridge token. Restart EqnTide.")
    content = None if body is None else json.dumps(body, ensure_ascii=False).encode()
    if content and len(content) > MAX_INPUT:
        raise ValueError("Select a smaller equation.")
    connection = http.client.HTTPConnection("127.0.0.1", 17890, timeout=8)
    try:
        connection.request("GET" if body is None else "POST", route, content,
                           {"Content-Type": "application/json", "X-EqnTide-Token": token})
        response = connection.getresponse()
        if response.status != 200:
            raise ValueError(f"Bridge returned HTTP {response.status}.")
        raw = response.read(MAX_RESPONSE + 1)
        if len(raw) > MAX_RESPONSE:
            raise ValueError("Bridge response is too large.")
        return json.loads(raw)
    finally:
        connection.close()


def is_preview_directory(directory):
    if directory.is_symlink():
        return False
    if directory == DATA / "previews":
        return True
    if not hasattr(os, "geteuid") or directory.name != f"eqntide-previews-{os.geteuid()}":
        return False
    info = directory.stat()
    if info.st_uid != os.geteuid() or info.st_mode & 0o077 or not stat.S_ISDIR(info.st_mode):
        return False
    roots = [Path(tempfile.gettempdir()), Path("/tmp")]
    if sys.platform == "darwin":
        # Office's sandbox TMPDIR can differ from the login bridge's user temp directory.
        result = subprocess.run(["/usr/bin/getconf", "DARWIN_USER_TEMP_DIR"], capture_output=True, text=True)
        if result.returncode == 0 and result.stdout.startswith("/"):
            roots.append(Path(result.stdout.strip()))
    return directory.parent.resolve() in {root.resolve() for root in roots}


def prune_powerpoint_cache():
    # VBA normally deletes each file right after embedding. Allow a day for interrupted sessions.
    cutoff = time.time() - 86400
    for path in CACHE.glob("*.png"):
        if not re.fullmatch(r"(?:eqntide-|tmp)[a-z0-9_]{8}\.png", path.name):
            continue
        try:
            info = path.lstat()
            if stat.S_ISREG(info.st_mode) and info.st_mtime < cutoff:
                path.unlink()
        except OSError:
            continue


def picture_reply(result, font, session):
    mathml = result.get("mathml")
    if not mathml or result.get("target_mode") != "mathtype":
        raise ValueError("Expected an editable equation picture.")
    width, height = float(result["width_pt"]), float(result["height_pt"])
    if not (0 < width <= 10000 and 0 < height <= 10000):
        raise ValueError("Invalid picture dimensions.")
    metadata = json.dumps(dict(mode="mathtype", mathml=mathml, latex=result.get("latex") or "",
                               font_pt=result.get("font_pt") or font, depth_pt=result.get("depth_pt") or 0),
                          separators=(",", ":"), allow_nan=False)
    preview = Path(result["png_path"])
    if session:
        expected = f"eqntide_{session}"
    else:
        identifier = uuid.UUID(preview.stem.removeprefix("eqntide_snippet_"))
        expected = f"eqntide_snippet_{identifier}"
    if (preview.name != expected + ".png" or not is_preview_directory(preview.parent)
            or preview.is_symlink() or not preview.is_file()):
        raise ValueError("Unexpected preview path.")
    with preview.open("rb") as stream:
        image = stream.read(MAX_RESPONSE + 1)
    if not image.startswith(b"\x89PNG\r\n\x1a\n") or len(image) > MAX_RESPONSE:
        raise ValueError("Invalid PNG preview.")
    # Give PowerPoint a path inside its sandbox. VBA removes it after embedding.
    CACHE.mkdir(parents=True, exist_ok=True, mode=0o700)
    if CACHE.is_symlink():
        raise ValueError("Unexpected PowerPoint cache path.")
    prune_powerpoint_cache()
    with tempfile.NamedTemporaryFile(dir=CACHE, prefix="eqntide-", suffix=".png", delete=False) as staged:
        staged.write(image)
    if not session:
        for extension in (".png", ".emf"):
            preview.with_suffix(extension).unlink(missing_ok=True)
    return f"picture\t{staged.name}\t{width}\t{height}\tEqnTide:{metadata}"


def ready(host, result, font, session=""):
    if host == "powerpoint":
        return picture_reply(result, font, session)
    package = result.get("flat_opc") or result.get("result")
    if not package or ET.fromstring(package).tag != "{http://schemas.microsoft.com/office/2006/xmlPackage}package":
        raise ValueError("Expected a Word equation package.")
    return "xml\t" + package


def selected_latex(text):
    # Let the shared scanner enforce inline, display and blank-line boundaries.
    selection = text.strip(" ").replace("\r\n", "\n").replace("\r", "\n").replace("\v", "\n")
    error = "Select one delimited LaTeX expression."
    if not selection:
        raise ValueError(error)
    matches = request("/analyze/latex", {"text": selection, "mode": "delimited"})["matches"]
    if len(matches) != 1 or matches[0]["raw"] != selection:
        raise ValueError(error)
    latex = matches[0]["latex"]
    # Display delimiters can enclose additional, unrelated dollar spans.
    if not latex.strip() or UNESCAPED_DOLLAR.search(latex):
        raise ValueError(error)
    return latex


def text_reply(latex):
    if not latex:
        raise ValueError("No LaTeX returned.")
    return "text\t$" + UNESCAPED_DOLLAR.sub(r"\1\\$", latex) + "$"


def dispatch(host, message):
    if host not in ("word", "powerpoint"):
        raise ValueError("Unknown Office application.")
    action, argument, raw_font, data = message.split("\t", 3)
    if action == "batch":
        request("/window/show", {"tab": "batch"})
        return "done"
    font = float(raw_font)
    if not math.isfinite(font) or not 1 <= font <= 200:
        raise ValueError("Invalid equation font size.")
    if action in ("ack", "cancel", "wait"):
        session = str(uuid.UUID(argument))
        route = f"/session/{session}/{action}"
        if action != "wait":
            request(route, {})
            return "done"
        result = request(route + "?timeout=1")
        if result.get("session_id") != session:
            raise ValueError("Unexpected editor session.")
        if result["status"] in ("timeout", "waiting", "cancelled"):
            return result["status"]
        if result["status"] == "ready":
            return ready(host, result, font, session)
        raise ValueError("Unexpected session status.")
    if action == "toggle" and argument == "delimited":
        data = selected_latex(data)
        argument = "latex"
    word_picture = host == "word" and action in ("edit", "toggle") and argument == "flat_opc_mathtype"
    if action not in ("insert", "edit", "toggle") or (
            not word_picture and argument not in ("mathml", "flat_opc", "latex", "metadata")):
        raise ValueError("Unsupported equation request.")
    if argument == "metadata":
        if host != "powerpoint" or not data.startswith("EqnTide:"):
            raise ValueError("Select an EqnTide picture.")
        meta = json.loads(data[8:])
        if meta.get("mode", "mathtype") != "mathtype":
            raise ValueError("Native PowerPoint equations are unsupported.")
        saved_font = float(meta.get("font_pt") or font)
        if 1 <= saved_font <= 200:
            font = saved_font
        argument = "mathml" if meta.get("mathml") else "latex"
        data = meta[argument]
        if action == "toggle" and argument == "latex" and data:
            return text_reply(data)
    if action != "insert" and not data.strip():
        raise ValueError("Select a single equation.")
    context = dict(action_id=str(uuid.uuid4()), source_app=host, operation=action, font_pt=font, data=data)
    if action == "toggle":
        output = "latex"
        if argument == "latex":
            output = "flat_opc_omml" if host == "word" else "picture"
        result = request("/convert/snippet", {**context, "from": argument, "to": output})
        if output == "latex":
            return text_reply(result.get("result"))
        return ready(host, result, font)
    mode = "mathtype" if word_picture or host == "powerpoint" else "omml"
    result = request("/session/open", dict(context, format=argument, target_mode=mode))
    session_id = str(uuid.UUID(result["session_id"]))
    if action == "edit" and not result.get("mathml"):
        request(f"/session/{session_id}/cancel", {})
        raise ValueError("The bridge could not decode the selected equation.")
    return "session\t" + session_id


if __name__ == "__main__":
    try:
        raw = sys.stdin.buffer.read(MAX_INPUT + 1)
        if len(raw) > MAX_INPUT:
            raise ValueError("Select a smaller equation.")
        reply = dispatch(sys.argv[1], raw.decode("utf-8-sig"))
    except (OSError, http.client.HTTPException):
        reply = "error\tCheck the EqnTide installation and start the local bridge."
    except (KeyError, TypeError, AttributeError, ValueError, ET.ParseError, RecursionError) as error:
        reply = "error\t" + (str(error)[:160] if type(error) is ValueError else "Invalid equation response.")
    sys.stdout.buffer.write(reply.encode("utf-8"))
