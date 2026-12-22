#!/usr/bin/env python3
"""Generate Office/WPS text from registered locale catalogs.

Run with --check for CI, --root PATH for a fixture/checkout, or --targets
word powerpoint wps-docs wps-slides to select hosts. Canonical target paths
are also accepted. VBA targets must already contain both generation markers;
default generation skips unwired VBA files, while --check requires all targets.
"""

import argparse
from collections import Counter
import json
import os
from pathlib import Path
from string import Formatter
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BEGIN_MARKER = "' BEGIN GENERATED ADDIN I18N"
END_MARKER = "' END GENERATED ADDIN I18N"
TARGETS = {
    "word": "addins/word/EqnTide.bas",
    "powerpoint": "addins/powerpoint/EqnTide.bas",
    "wps-docs": "addins/wps-docs/scripts/i18n.js",
    "wps-slides": "addins/wps-slides/scripts/i18n.js",
}
BUTTONS = {
    "insert": "btnInsertEquation",
    "edit": "btnEditEquation",
    "toggle": "btnToggleLatex",
    "batch": "btnBatchConverter",
}
DIALOG_CODES = (
    "action_busy", "bridge_request_failed", "bridge_unavailable",
    "edit_failed", "edit_invalid_picture_metadata", "edit_multiple_selected",
    "edit_select_single_equation", "insert_failed", "no_active_document",
    "no_active_slide", "omml_unsupported_in_slides", "toggle_error",
    "toggle_failed", "toggle_nothing_found", "toggle_partial",
    "toggle_recovery_stopped", "toggle_unsupported_formula", "uri_handler_missing",
    "found", "converted", "skipped",
)
HOST_DIALOG_CODES = {
    "edit_multiple_selected", "edit_select_single_equation",
    "toggle_nothing_found", "toggle_recovery_stopped",
}


def placeholders(text):
    """Return placeholder names and multiplicities, rejecting malformed syntax."""
    fields = Counter()
    for _, field, spec, conversion in Formatter().parse(text):
        if field is not None:
            if not field.isidentifier() or spec or conversion:
                raise ValueError("Only simple {name} placeholders are supported")
            fields[field] += 1
    return fields


def _unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("Duplicate JSON key: " + key)
        result[key] = value
    return result


def _read_json(path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=_unique_object)


def load_catalogs(root=ROOT):
    """Load manifest languages and validate add-in and dialog key/placeholder parity."""
    root = Path(root)
    manifest = _read_json(root / "locales/manifest.json")
    languages = [entry["code"] for entry in manifest]
    if "en" not in languages or len(languages) != len(set(languages)):
        raise ValueError("Locale manifest needs en and unique language codes")
    catalogs = {}
    for lang in languages:
        if not isinstance(lang, str) or not lang or any(
            character not in "abcdefghijklmnopqrstuvwxyz0123456789-_" for character in lang
        ):
            raise ValueError("Invalid locale code: " + repr(lang))
        addin = _read_json(root / "locales" / lang / "addin.json")
        desktop = _read_json(root / "locales" / lang / "desktop.json")
        dialogs = {key: value for key, value in desktop.items() if key.startswith("addin_dialog.")}
        if not addin or not dialogs:
            raise ValueError(lang + ": add-in and dialog catalogs must not be empty")
        catalogs[lang] = {"addin": addin, "dialogs": dialogs}
    for lang, sections in catalogs.items():
        for section, entries in sections.items():
            reference = catalogs["en"][section]
            if entries.keys() != reference.keys():
                raise ValueError(
                    lang + "/" + section + ": key parity mismatch; missing="
                    + repr(sorted(reference.keys() - entries.keys())) + ", extra="
                    + repr(sorted(entries.keys() - reference.keys()))
                )
            for key, value in entries.items():
                if not isinstance(value, str) or not value.strip():
                    raise ValueError(lang + ": empty or non-string value for " + key)
                if placeholders(value) != placeholders(reference[key]):
                    raise ValueError(lang + ": placeholder parity mismatch for " + key)
    return catalogs


def resolve_catalog(host, catalogs):
    """Map canonical source keys to host control IDs and canonical dialog codes."""
    if host not in TARGETS:
        raise ValueError("Unknown host: " + host)
    document_host = host in ("word", "wps-docs")
    host_kind = "document" if document_host else "slides"
    host_name = {
        "word": "Word", "powerpoint": "PowerPoint",
        "wps-docs": "WPS Writer", "wps-slides": "WPS Slides",
    }[host]
    group_ids = ("EqnTideEqGroup", "EqnTideToolsGroup") if host in (
        "word", "powerpoint"
    ) else ("GroupEquation", "GroupConvert")
    resolved = {}
    for lang, sections in catalogs.items():
        addin, dialogs = sections["addin"], sections["dialogs"]
        entries = {
            "ribbon." + group_ids[0] + ".label": addin["ribbon.group.equations"],
            "ribbon." + group_ids[1] + ".label": addin["ribbon.group.tools"],
        }
        for name, control_id in BUTTONS.items():
            for attribute in ("label", "screentip", "supertip"):
                source = "ribbon." + name + ".label"
                if attribute == "supertip":
                    variant = host_kind
                    if not document_host and name in ("insert", "toggle"):
                        variant = "powerpoint" if host == "powerpoint" else "wps_slides"
                    source = "ribbon." + name + ".supertip." + variant
                entries["ribbon." + control_id + "." + attribute] = addin[source]
        for code in DIALOG_CODES:
            source = code + "_" + host_kind if code in HOST_DIALOG_CODES else code
            entries["dialog." + code] = dialogs["addin_dialog." + source].replace(
                "{host}", host_name
            )
        if host == "word":
            for key in ("status.converting", "status.scanning"):
                entries[key] = addin[key]
        if host == "wps-docs":
            for key in ("progress.replacing_with_latex", "progress.inserting"):
                entries[key] = addin[key]
        resolved[lang] = dict(sorted(entries.items()))
    return resolved


def encode_vba_string(text):
    """Return ASCII VBA expressions, each <=180 columns, preserving UTF-16 units.

    Each expression is assigned with a separate res = res & statement, so even
    arbitrarily long text requires no VBA line continuations.
    """
    tokens = []
    literal = ""

    def flush_literal():
        nonlocal literal
        if literal:
            tokens.append('"' + literal.replace('"', '""') + '"')
            literal = ""

    encoded = text.encode("utf-16-le", errors="surrogatepass")
    for offset in range(0, len(encoded), 2):
        unit = int.from_bytes(encoded[offset:offset + 2], "little")
        if 32 <= unit <= 126:
            literal += chr(unit)
            if len(literal) >= 50:
                flush_literal()
        else:
            flush_literal()
            tokens.append("ChrW$(&H%04X)" % unit)
    flush_literal()
    expressions = []
    current = ""
    for token in tokens:
        candidate = current + " & " + token if current else token
        if len(candidate) > 180:
            expressions.append(current)
            current = token
        else:
            current = candidate
    expressions.append(current or '""')
    return expressions


def render_vba_i18n_block(host, root=ROOT):
    """Render a marked ASCII lookup block for word or powerpoint."""
    if host not in ("word", "powerpoint"):
        raise ValueError("VBA host must be word or powerpoint")
    catalogs = resolve_catalog(host, load_catalogs(root))
    lines = [
        BEGIN_MARKER,
        "' Generated by scripts/sync_addin_locales.py; do not edit.",
        "Private Function LookupAddinText(ByVal lang As String, ByVal key As String) As String",
        "    Select Case lang",
    ]
    # Separate procedures keep each language below VBA's procedure size limit.
    for lang in catalogs:
        if lang != "en":
            lines.extend([
                '        Case "' + lang + '"',
                "            LookupAddinText = LookupAddinText_" + lang.replace("-", "_") + "(key)",
            ])
    lines.extend([
        "        Case Else",
        "            LookupAddinText = LookupAddinText_en(key)",
        "    End Select", "End Function",
    ])
    for lang, entries in catalogs.items():
        lines.extend([
            "",
            "Private Function LookupAddinText_" + lang.replace("-", "_")
            + "(ByVal key As String) As String",
            "    Dim res As String",
            "    Select Case key",
        ])
        for key, value in entries.items():
            lines.append('        Case "' + key + '"')
            lines.append('            res = ""')
            lines.extend("            res = res & " + expression for expression in encode_vba_string(value))
        lines.extend([
            "    End Select",
            "    LookupAddinText_" + lang.replace("-", "_") + " = res",
            "End Function",
        ])
    return "\n".join(lines + [END_MARKER]) + "\n"


WPS_HELPERS = r'''
var g_uiLanguage = null;
var g_ribbonLanguage = null;

function normalizeEqnTideLanguage(raw) {
  var language = String(raw || "").replace(/^\s+|\s+$/g, "").toLowerCase();
  return Object.prototype.hasOwnProperty.call(EQNTIDE_I18N_CATALOG, language) ? language : "en";
}

function getEqnTideLanguage(forceReload) {
  if (!forceReload && g_uiLanguage !== null) return g_uiLanguage;
  var candidates = [];
  function pushCandidate(candidatePath) {
    if (candidatePath && candidates.indexOf(candidatePath) === -1) candidates.push(candidatePath);
  }
  try {
    if (typeof wps !== "undefined" && wps && wps.FileSystem && typeof wps.FileSystem.ReadFile === "function") {
      var homePath = "";
      var tempPath = "";
      if (wps.Env && typeof wps.Env.GetHomePath === "function") {
        try { homePath = String(wps.Env.GetHomePath() || ""); } catch (error) {}
      }
      if (wps.Env && typeof wps.Env.GetTempPath === "function") {
        try { tempPath = String(wps.Env.GetTempPath() || ""); } catch (error) {}
      }
      if (homePath) {
        homePath = homePath.replace(/\/+$/, "");
        var macLanguage = homePath + "/Library/Application Support/com.eqntide.EqnTide/ui.language";
        if (typeof navigator !== "undefined" && /mac/i.test(navigator.platform || "")) pushCandidate(macLanguage);
        pushCandidate(homePath + "/.local/share/eqntide/ui.language");
        pushCandidate(macLanguage);
      }
      var isWindows = (typeof navigator !== "undefined" && /win/i.test(navigator.platform || "")) ||
        /^[A-Za-z]:[\\/]/.test(homePath) || /^[A-Za-z]:[\\/]/.test(tempPath);
      if (isWindows) {
        if (tempPath) {
          var localApp = tempPath.replace(/[\\/]+Temp[\\/]?$/i, "");
          if (localApp && localApp !== tempPath) {
            pushCandidate(localApp.replace(/\//g, "\\") + "\\eqntide\\EqnTide\\data\\ui.language");
          }
        }
        if (homePath) {
          var winHome = homePath.replace(/[\\/]+$/, "").replace(/\//g, "\\");
          if (winHome) pushCandidate(winHome + "\\AppData\\Local\\eqntide\\EqnTide\\data\\ui.language");
        }
      }
      for (var i = 0; i < candidates.length; i++) {
        try {
          var raw = wps.FileSystem.ReadFile(candidates[i]);
          if (raw && String(raw).replace(/^\s+|\s+$/g, "")) {
            g_uiLanguage = normalizeEqnTideLanguage(raw);
            return g_uiLanguage;
          }
        } catch (error) {}
      }
    }
  } catch (error) {}
  var fallback = "";
  try {
    if (typeof window !== "undefined") fallback = window.EQNTIDE_UI_LANGUAGE || "";
    if (!fallback && typeof EQNTIDE_UI_LANGUAGE !== "undefined") fallback = EQNTIDE_UI_LANGUAGE;
  } catch (error) {}
  g_uiLanguage = normalizeEqnTideLanguage(fallback);
  return g_uiLanguage;
}

function refreshEqnTideLanguage(callback) {
  getEqnTideLanguage(true);
  try {
    var hasFileSystem = typeof wps !== "undefined" && wps && wps.FileSystem &&
      typeof wps.FileSystem.ReadFile === "function";
    if (!hasFileSystem && typeof document !== "undefined" && document && document.head) {
      var script = document.createElement("script");
      script.type = "text/javascript";
      script.src = "ui-language.js?t=" + Date.now();
      var finish = function () {
        script.onload = script.onerror = null;
        getEqnTideLanguage(true);
        if (script.parentNode) script.parentNode.removeChild(script);
        if (callback) callback();
      };
      script.onload = finish;
      script.onerror = finish;
      document.head.appendChild(script);
      return;
    }
  } catch (error) {}
  if (callback) callback();
}

function tAddin(key, fallbackText) {
  var catalog = EQNTIDE_I18N_CATALOG[getEqnTideLanguage()];
  if (Object.prototype.hasOwnProperty.call(catalog, key)) return catalog[key];
  if (Object.prototype.hasOwnProperty.call(EQNTIDE_I18N_CATALOG.en, key)) return EQNTIDE_I18N_CATALOG.en[key];
  return fallbackText || "";
}

function hostGetLabel(control) {
  return tAddin("ribbon." + (control && control.Id) + ".label");
}

function hostGetScreentip(control) {
  return tAddin("ribbon." + (control && control.Id) + ".screentip");
}

function hostGetSupertip(control) {
  return tAddin("ribbon." + (control && control.Id) + ".supertip");
}

function refreshRibbonLanguage() {
  var language = getEqnTideLanguage(true);
  if (language === g_ribbonLanguage) return;
  g_ribbonLanguage = language;
  if (typeof g_ribbonUI === "undefined" || !g_ribbonUI) return;
  try {
    if (typeof g_ribbonUI.Invalidate === "function") {
      g_ribbonUI.Invalidate();
      return;
    }
  } catch (error) {}
  var controls = __CONTROL_IDS__;
  for (var i = 0; i < controls.length; i++) {
    try { g_ribbonUI.InvalidateControl(controls[i]); } catch (error) {}
  }
}

EqnTideModules.register("i18n", "state");
'''


def render_wps_i18n_js(host, root=ROOT):
    """Render a complete UTF-8 ES5 ordinary script registered after state."""
    if host not in ("wps-docs", "wps-slides"):
        raise ValueError("WPS host must be wps-docs or wps-slides")
    catalog = resolve_catalog(host, load_catalogs(root))
    controls = ["GroupEquation", "GroupConvert"] + list(BUTTONS.values())
    helpers = WPS_HELPERS.replace("__CONTROL_IDS__", json.dumps(controls))
    return (
        "// Generated by scripts/sync_addin_locales.py; do not edit.\n"
        + "var EQNTIDE_I18N_CATALOG = "
        + json.dumps(catalog, ensure_ascii=False, indent=2).replace("\u2028", "\\u2028").replace("\u2029", "\\u2029")
        + ";\n" + helpers
    )


def _replace_vba_block(original, rendered):
    begin, end = BEGIN_MARKER.encode("ascii"), END_MARKER.encode("ascii")
    if original.count(begin) != 1 or original.count(end) != 1:
        raise ValueError("expected exactly one BEGIN/END GENERATED ADDIN I18N marker pair")
    start, stop = original.index(begin), original.index(end)
    if stop <= start:
        raise ValueError("generated markers are reversed")
    newline = b"\r\n" if b"\r\n" in original else b"\n"
    generated = rendered.rstrip("\n").replace("\n", newline.decode("ascii")).encode("ascii")
    return original[:start] + generated + original[stop + len(end):]


def _atomic_write(path, content):
    path.parent.mkdir(parents=True, exist_ok=True)
    mode = path.stat().st_mode & 0o777 if path.exists() else 0o644
    temporary_path = None
    try:
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as temporary:
            temporary_path = Path(temporary.name)
            temporary.write(content)
        temporary_path.chmod(mode)
        os.replace(temporary_path, path)
    finally:
        if temporary_path is not None:
            temporary_path.unlink(missing_ok=True)


def main(argv=None):
    """Generate selected targets or fail with a diagnostic on catalog/target drift."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify all selected targets without writing")
    parser.add_argument("--root", type=Path, default=ROOT, help="repository/fixture root")
    parser.add_argument("--targets", nargs="+", help="host names or canonical relative target paths")
    args = parser.parse_args(argv)
    try:
        load_catalogs(args.root)
        hosts = []
        for target in args.targets or TARGETS:
            host = target if target in TARGETS else next(
                (name for name, path in TARGETS.items() if path == target), None
            )
            if host is None:
                raise ValueError("Unknown target: " + target)
            if host not in hosts:
                hosts.append(host)
        planned = []
        errors = []
        for host in hosts:
            path = args.root / TARGETS[host]
            original = path.read_bytes() if path.exists() else None
            if host in ("word", "powerpoint"):
                if original is None or (
                    BEGIN_MARKER.encode() not in original and END_MARKER.encode() not in original
                ):
                    message = str(path) + ": missing VBA generation markers"
                    if args.check or args.targets:
                        errors.append(message)
                    else:
                        print("Skipped " + message)
                    continue
                try:
                    content = _replace_vba_block(original, render_vba_i18n_block(host, args.root))
                except ValueError as error:
                    errors.append(str(path) + ": " + str(error))
                    continue
            else:
                rendered_js = render_wps_i18n_js(host, args.root)
                if original is not None and b"\r\n" in original:
                    rendered_js = rendered_js.replace("\n", "\r\n")
                content = rendered_js.encode("utf-8")
            if original != content:
                if args.check:
                    errors.append(str(path) + ": missing or out of date; run scripts/sync_addin_locales.py")
                else:
                    planned.append((path, content))
        if errors:
            raise ValueError("\n".join(errors))
        for path, content in planned:
            _atomic_write(path, content)
            print("Updated " + str(path))
        return 0
    except (OSError, ValueError, KeyError, TypeError) as error:
        print("Add-in locale sync failed: " + str(error), file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
