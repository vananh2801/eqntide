// Bridge-backed LaTeX scanning helpers.

var MAX_TIKZ_STORY_CONTEXT_CHARS = 4 * 1024 * 1024;

function normalizeLatexMatch(match, offset) {
  var shift = typeof offset === "number" ? offset : 0;
  var delimiter = match.delimiter || "";
  return {
    start: match.utf16_start + shift,
    end: match.utf16_end + shift,
    raw: match.raw,
    latex: match.latex,
    delimiter: delimiter,
    isDisplay: delimiter === "$$" || delimiter === "\\["
  };
}

/** Check whether text could contain delimited LaTeX ($...$, $$...$$, \[...\], \(...\)). */
function hasDelimitedLatexCue(text) {
  if (!text || typeof text !== "string") return false;
  var firstDollar = text.indexOf("$");
  if (firstDollar !== -1 && text.indexOf("$", firstDollar + 1) !== -1) return true;
  return text.indexOf("\\[") !== -1 || text.indexOf("\\(") !== -1;
}

/** Delegate LaTeX delimiter/caret/bare scanning to POST /analyze/latex. */
function analyzeLatexRemote(text, options, callback) {
  options = options || {};
  if (!text || typeof text !== "string") {
    callback(null, { status: "ok", matches: [], enclosing_index: null, is_bare_latex: false });
    return;
  }
  var scanMode = options.mode || "delimited";
  var hasWindow = typeof options.selection_start_utf16 === "number" &&
    typeof options.selection_end_utf16 === "number";
  var cueText = hasWindow
    ? text.slice(options.selection_start_utf16, options.selection_end_utf16)
    : text;
  // Delimited/caret scans need at least two "$", "\\[", or "\\("; skip plain prose.
  if (scanMode !== "bare_check" && !hasDelimitedLatexCue(cueText)) {
    callback(null, { status: "ok", matches: [], enclosing_index: null, is_bare_latex: false });
    return;
  }
  var payload = {
    text: text,
    mode: scanMode,
    max_match_len: typeof options.max_match_len === "number" ? options.max_match_len : MAX_LATEX_SPAN
  };
  if (typeof options.caret_utf16 === "number") {
    payload.caret_utf16 = options.caret_utf16;
  }
  if (hasWindow) {
    payload.selection_start_utf16 = options.selection_start_utf16;
    payload.selection_end_utf16 = options.selection_end_utf16;
  }
  ajaxPost(BRIDGE_URL + "/analyze/latex", JSON.stringify(payload), function (status, responseText) {
    var json = parseJsonSafe(responseText);
    if (status === 200 && json && Array.isArray(json.matches)) {
      callback(null, json);
    } else {
      var errMsg = (json && json.error) || responseText || ("HTTP " + status);
      callback(errMsg, null);
    }
  }, 15000);
}

function estimateSnippetItemBytes(itemPayload) {
  try {
    return JSON.stringify(itemPayload).length * 2 + 16;
  } catch (_) {
    return String(itemPayload.data || "").length * 2 + 128;
  }
}
