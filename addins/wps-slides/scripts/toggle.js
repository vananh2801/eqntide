// wps-slides: toggle responsibilities.

function ToggleLatex() {
  wpsLog("ToggleLatex clicked");
  var actionId = newActionId();
  try {
    var selection = getSelection();
    var type = selectionType(selection);
    var shapes = selectedShapes(selection);
    var summary = newSummary();
    var equationShapes = [];
    var pendingTextScans = [];
    var skippedOmml = 0;

    if (type === PP_SELECTION_TEXT) {
      var text = textContext(selection);
      var textShapeMeta = (text && text.shape) ? readMeta(text.shape) : null;
      if (textShapeMeta) {
        if (textShapeMeta.mode === "omml") {
          skippedOmml++;
        } else {
          equationShapes.push({ shape: text.shape, meta: textShapeMeta });
        }
      } else if (text) {
        var fullText = "";
        try { fullText = String(text.full.Text || ""); } catch (_) {}
        if (text.length > 0) {
          var selectedSlice = fullText.slice(text.start, text.start + text.length);
          if (hasDelimitedLatexCue(selectedSlice)) {
            pendingTextScans.push({
              source: text,
              scanText: selectedSlice,
              mode: "delimited",
              offset: text.start
            });
          }
        } else if (hasDelimitedLatexCue(fullText)) {
          pendingTextScans.push({
            source: text,
            scanText: fullText,
            mode: "caret",
            caret_utf16: text.start,
            offset: 0
          });
        }
      }
    } else {
      for (var i = 0; i < shapes.length; i++) {
        var shapeMeta = readMeta(shapes[i]);
        if (shapeMeta) {
          if (shapeMeta.mode === "omml") {
            skippedOmml++;
          } else {
            equationShapes.push({ shape: shapes[i], meta: shapeMeta });
          }
          continue;
        }
        var frameText = shapeText(shapes[i]);
        if (!frameText || !hasDelimitedLatexCue(frameText)) continue;
        var frame = shapes[i].TextFrame.TextRange;
        pendingTextScans.push({
          source: { selection: frame, full: frame, shape: shapes[i], start: 0, length: frameText.length, slide: shapeSlide(shapes[i]) },
          scanText: frameText,
          mode: "delimited",
          offset: 0
        });
      }
    }

    if (equationShapes.length === 0 && pendingTextScans.length === 0) {
      if (skippedOmml > 0) {
        g_lastToggleSummary = summary;
        alert("Native OMML equations are not supported in WPS Slides.");
      } else {
        reportSummary(summary);
      }
      return;
    }

    function finish() {
      reportSummary(summary);
    }

    function convertText(textSources) {
      if (textSources.length === 0) {
        finish();
        return;
      }
      var textItems = [];
      for (var sIdx = 0; sIdx < textSources.length; sIdx++) {
        var entry = textSources[sIdx];
        var fontPt = getSlideFontSize(entry.source.selection);
        var ordered = entry.matches.slice().sort(function (left, right) { return right.start - left.start; });
        for (var mIdx = 0; mIdx < ordered.length; mIdx++) {
          var match = ordered[mIdx];
          textItems.push({
            id: String(textItems.length),
            data: match.raw,
            from: "latex",
            to: "picture",
            font_pt: fontPt,
            source: entry.source,
            match: match
          });
        }
      }
      summary.found += textItems.length;
      convertSnippetsChunked(
        actionId,
        "toggle_tex",
        textItems,
        function (chunk, resultsById, chunkError) {
          if (chunkError) {
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "convert_snippets",
              message: chunkError.message
            });
            for (var cIdx = 0; cIdx < chunk.length; cIdx++) {
              summary.skipped++;
              summary.errors.push("Bridge error " + chunkError.status + ": " + chunkError.message);
            }
            return;
          }
          for (var cIdx2 = 0; cIdx2 < chunk.length; cIdx2++) {
            var chunkEntry = chunk[cIdx2];
            applyConvertedLatexResult(chunkEntry.item, resultsById[chunkEntry.payload.id], summary, actionId);
          }
        },
        finish
      );
    }

    function convertShapes(textSources) {
      if (equationShapes.length === 0) {
        convertText(textSources);
        return;
      }
      var selectConvertedBox = equationShapes.length === 1;
      var directShapes = [];
      var mathmlShapeItems = [];
      for (var sIdx = 0; sIdx < equationShapes.length; sIdx++) {
        var eqEntry = equationShapes[sIdx];
        var shape = eqEntry.shape;
        var meta = eqEntry.meta;
        summary.found++;
        if (meta.latex) {
          directShapes.push({ shape: shape, meta: meta, latex: meta.latex });
        } else if (meta.mathml) {
          mathmlShapeItems.push({
            id: String(mathmlShapeItems.length),
            data: meta.mathml,
            from: "mathml",
            to: "latex",
            font_pt: meta.fontPt,
            shape: shape,
            meta: meta
          });
        } else {
          summary.skipped++;
          summary.errors.push("No LaTeX source stored for an equation shape.");
        }
      }
      for (var dIdx = 0; dIdx < directShapes.length; dIdx++) {
        applyEquationShapeToLatex(
          directShapes[dIdx].shape,
          directShapes[dIdx].meta,
          directShapes[dIdx].latex,
          summary,
          actionId,
          selectConvertedBox
        );
      }
      if (mathmlShapeItems.length === 0) {
        convertText(textSources);
        return;
      }
      convertSnippetsChunked(
        actionId,
        "toggle_tex",
        mathmlShapeItems,
        function (chunk, resultsById, chunkError) {
          if (chunkError) {
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "convert_snippets",
              message: chunkError.message
            });
            for (var cIdx = 0; cIdx < chunk.length; cIdx++) {
              summary.skipped++;
              summary.errors.push("Bridge error " + chunkError.status + ": " + chunkError.message);
            }
            return;
          }
          for (var cIdx2 = 0; cIdx2 < chunk.length; cIdx2++) {
            var entry = chunk[cIdx2];
            var res = resultsById[entry.payload.id];
            var resolvedLatex = (res && res.ok && res.status === 200 && res.result) ? String(res.result) : "";
            applyEquationShapeToLatex(entry.item.shape, entry.item.meta, resolvedLatex, summary, actionId, selectConvertedBox);
          }
        },
        function () {
          convertText(textSources);
        }
      );
    }

    ensureBridgeRunning(function () {
      if (pendingTextScans.length === 0) {
        convertShapes([]);
        return;
      }
      var scanMatches = new Array(pendingTextScans.length);
      var scanErrors = new Array(pendingTextScans.length);
      runWithConcurrency(pendingTextScans, MAX_ANALYZE_CONCURRENCY, function (scan, index, next) {
        analyzeLatexRemote(scan.scanText, { mode: scan.mode, caret_utf16: scan.caret_utf16 }, function (err, analysis) {
          if (err) {
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "analyze_latex",
              message: err,
              context_preview: scan.scanText
            });
            scanErrors[index] = "LaTeX analysis failed: " + err;
            next();
            return;
          }
          var matches = [];
          if (scan.mode === "caret") {
            if (typeof analysis.enclosing_index === "number" && analysis.matches[analysis.enclosing_index]) {
              matches = [normalizeLatexMatch(analysis.matches[analysis.enclosing_index], 0)];
            }
          } else {
            matches = analysis.matches.map(function (item) {
              return normalizeLatexMatch(item, scan.offset);
            });
          }
          if (matches.length > 0) {
            scanMatches[index] = { source: scan.source, matches: matches };
          }
          next();
        });
      }, function () {
        var textSources = [];
        for (var idx = 0; idx < pendingTextScans.length; idx++) {
          if (scanErrors[idx]) summary.errors.push(scanErrors[idx]);
          if (scanMatches[idx]) textSources.push(scanMatches[idx]);
        }
        if (equationShapes.length === 0 && textSources.length === 0) {
          if (summary.errors.length > 0) {
            alert("Failed to analyze LaTeX in selection:\n" + summary.errors.slice(0, 3).join("\n"));
          } else if (skippedOmml > 0) {
            g_lastToggleSummary = summary;
            alert("Native OMML equations are not supported in WPS Slides.");
          } else {
            reportSummary(summary);
          }
          return;
        }
        convertShapes(textSources);
      });
    });
  } catch (err) {
    var errMsg = err && err.message ? err.message : String(err);
    wpsLog("ToggleLatex error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "toggle_tex",
      stage: "toggle_prepare",
      message: errMsg
    });
    alert("Toggle LaTeX failed: " + errMsg);
  }
}

// ---------------------------------------------------------------------------
// 4. Batch Converter
// ---------------------------------------------------------------------------


EqnTideModules.register("toggle", "conversion");
