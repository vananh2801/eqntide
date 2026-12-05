// wps-docs: batch responsibilities.

function batchNow() {
  return typeof performance !== "undefined" && typeof performance.now === "function"
    ? performance.now() : Date.now();
}

/** Apply one chunk's results progressively in small DOM slices with UI yields. */
function applyChunkProgressively(entries, applyEntry, onProgress, onDone) {
  var index = 0;
  function drainSlice() {
    try {
      var end = Math.min(entries.length, index + BATCH_DOM_CHUNK_SIZE);
      while (index < end) {
        var err = applyEntry(entries[index]);
        if (err) {
          onDone(err);
          return;
        }
        index++;
      }
      onProgress(index);
      if (index >= entries.length) {
        onDone(null);
      } else if (typeof setTimeout === "function") {
        setTimeout(drainSlice, 0);
      } else {
        drainSlice();
      }
    } catch (error) {
      onDone(String(error && error.message ? error.message : error));
    }
  }
  drainSlice();
}

// WPS can reassign part and relationship IDs when a neighboring range is
// replaced. Compare the equation data instead of the serialized package.
function toggleSourceSignature(xml, isOmml) {
  var parts = /<(?:[\w.-]+:)?part\b([^>]*)>([\s\S]*?)<\/(?:[\w.-]+:)?part\s*>/gi;
  var oleMtef = [];
  var embedded = [];
  var mediaMtef = [];
  var media = [];
  var part;
  while ((part = parts.exec(xml))) {
    var name = /\b(?:[\w.-]+:)?name=["']\/?word\/(embeddings|media)\//i.exec(part[1]);
    if (!name) continue;
    var binMatch = /<(?:[\w.-]+:)?binaryData\b[^>]*>([\s\S]*?)<\/(?:[\w.-]+:)?binaryData\s*>/i.exec(part[2]);
    if (!binMatch) continue;
    var cleanB64 = binMatch[1].replace(/\s/g, "");
    if (name[1].toLowerCase() === "embeddings") {
      var oleInfo = null;
      if (typeof atob === "function") {
        try { oleInfo = extractOleSignature(atob(cleanB64)); } catch (_) {}
      }
      if (oleInfo && oleInfo.kind === "mtef") oleMtef.push(oleInfo.sig);
      else embedded.push(oleInfo ? oleInfo.sig : hashToggleSource(cleanB64));
    } else {
      var metaMtef = null;
      if (typeof atob === "function") {
        try { metaMtef = extractMetafileMtef(atob(cleanB64)); } catch (_) {}
      }
      if (metaMtef) mediaMtef.push("mtef:" + hashToggleSource(metaMtef));
      media.push(hashToggleSource(cleanB64));
    }
  }
  if (!isOmml && oleMtef.length && !embedded.length) return oleMtef.sort().join(",");
  if (!isOmml && (oleMtef.length || embedded.length)) {
    return "ole:" + oleMtef.concat(embedded).sort().join(",");
  }
  var math = xml.match(/<(?:[\w.-]+:)?oMath(?=[\s/>])(?:[^>]*\/>|[\s\S]*?<\/(?:[\w.-]+:)?oMath\s*>)/g);
  if (math) {
    return "omml:" + hashToggleSource(math.join("").replace(/\s+(?:xmlns(?::[\w.-]+)?|[\w.-]+:rsid[\w.-]*)=["'][^"']*["']/g, ""));
  }
  if (!isOmml && mediaMtef.length) return mediaMtef.sort().join(",");
  if (!isOmml && media.length) return "media:" + media.sort().join(",");
  return "xml:" + hashToggleSource(
    xml.replace(/\s+(?:xmlns(?::[\w.-]+)?|[\w.-]+:(?:rsid[\w.-]*|paraId|textId)|ObjectID|ShapeID|id|[\w.-]+:id|[\w.-]+:embed|[\w.-]+:name)=["'][^"']*["']/gi, "")
  );
}

function hashToggleSource(text) {
  var first = 2166136261;
  var second = 0;
  for (var i = 0; i < text.length; i++) {
    var code = text.charCodeAt(i);
    first = Math.imul(first ^ code, 16777619);
    second = Math.imul(second, 31) + code | 0;
  }
  return text.length + ":" + first + ":" + second;
}

function toggleDocumentIsCurrent(doc) {
  var active = wps.Application.ActiveDocument;
  return !!active && (active === doc || (doc.FullName && active.FullName === doc.FullName));
}


function createToggleProgress(total) {
  var pane = null;
  var lastPhase = "";
  var lastUpdate = -Infinity;
  return {
    update: function (phase, count) {
      if (total < 2) return;
      var now = batchNow();
      if (lastPhase && now - lastUpdate < 500) return;
      lastPhase = phase;
      lastUpdate = now;
      try {
        wps.PluginStorage.setItem(TOGGLE_PROGRESS_KEY, phase + " (" + count + " / " + total + ")…");
        if (!pane && count === 0) {
          if (!g_toggleProgressPane) {
            g_toggleProgressPane = wps.CreateTaskPane(new URL("toggle-progress.html", location.href).href, "EqnTide");
          }
          pane = g_toggleProgressPane;
          if (pane) {
            pane.DockPosition = 3; // msoCTPDockPositionBottom
            if (pane.DockPosition === 3) {
              pane.Visible = true;
              pane.Height = 48;
            }
          }
        }
      } catch (_) {}
    },
    clear: function () {
      if (total < 2) return;
      try { if (pane) pane.Visible = false; } catch (_) { g_toggleProgressPane = null; }
      try { wps.PluginStorage.removeItem(TOGGLE_PROGRESS_KEY); } catch (_) {}
    }
  };
}

function runToggleBatch(total, runBatch) {
  if (g_latexBatchActive) return;
  g_latexBatchActive = true;
  g_toggleDocumentChanged = false;
  var progress = createToggleProgress(total);
  function finish() {
    progress.clear();
    g_latexBatchActive = false;
  }
  try {
    runBatch(progress.update, finish);
  } catch (err) {
    finish();
    throw err;
  }
}

/**
 * Batch convert multiple LaTeX formulas in a highlighted range to MathType in-place.
 */

EqnTideModules.register("batch", "extraction");
