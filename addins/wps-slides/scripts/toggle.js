// wps-slides: toggle responsibilities.

function ToggleLatex(captured) {
  wpsLog("ToggleLatex clicked");
  var actionId = newActionId();
  var action = captured || null;
  try {
    action = beginOfficeAction("toggle_tex", captured);
    if (!action) return;
    actionId = action.actionId;
    var click = action.clickSelection || captureEditSelection();
    var activeSlide = currentSlide() || (click.text && click.text.slide) || (click.shapes && click.shapes.length > 0 && shapeSlide(click.shapes[0]));
    if (!activeSlide) {
      finishOfficeAction(action, "failed", false);
      notifyEqnTide({ code: "no_active_slide", level: "info", message: "Open a presentation slide before editing equations." });
      return;
    }
    var type = click.type;
    var shapes = click.shapes;
    var summary = newSummary();
    var equationShapes = [];
    var pendingTextScans = [];
    var skippedOmml = 0;

    if (type === PP_SELECTION_TEXT) {
      var text = click.text;
      if (text && text.snapshot && text.snapshot.tikzTag) {
        text = null;
      }
      if (text && text.snapshot && text.snapshot.captureError) {
        summary.found++;
        summary.skipped++;
        summary.errors.push(text.snapshot.captureError);
      } else {
        var textShapeMeta = (text && text.snapshot) ? text.snapshot.meta : null;
        if (textShapeMeta) {
          if (textShapeMeta.mode === "omml") {
            skippedOmml++;
          } else {
            equationShapes.push({ shape: text.shape, meta: textShapeMeta, snapshot: text.snapshot });
          }
        } else if (text) {
          var fullText = "";
          try { fullText = String(text.full.Text || ""); } catch (_) {}
          if (text.length > 0) {
            var selectedSlice = fullText.slice(text.start, text.start + text.length);
            var trimmedSlice = selectedSlice.trim();
            var useWindow = fullText.indexOf("\\begin{tikzpicture}") !== -1 &&
              fullText.length <= MAX_TIKZ_STORY_CONTEXT_CHARS &&
              (text.start > 0 || text.length < fullText.length);
            if (hasDelimitedLatexCue(selectedSlice)) {
              pendingTextScans.push({
                source: text,
                scanText: useWindow ? fullText : selectedSlice,
                selectedText: selectedSlice,
                mode: "delimited",
                offset: text.start,
                selectionStartUtf16: useWindow ? text.start : undefined,
                selectionEndUtf16: useWindow ? (text.start + text.length) : undefined,
                allowBareFallback: trimmedSlice.length > 0 && trimmedSlice.length <= MAX_LATEX_SPAN
              });
            } else if (trimmedSlice.length > 0 && trimmedSlice.length <= MAX_LATEX_SPAN) {
              pendingTextScans.push({
                source: text,
                scanText: useWindow ? fullText : selectedSlice,
                selectedText: selectedSlice,
                mode: "bare_check",
                offset: text.start,
                selectionStartUtf16: useWindow ? text.start : undefined,
                selectionEndUtf16: useWindow ? (text.start + text.length) : undefined
              });
            }
          } else if (hasDelimitedLatexCue(fullText)) {
            pendingTextScans.push({
              source: text,
              scanText: fullText,
              selectedText: fullText,
              mode: "caret",
              caret_utf16: text.start,
              offset: 0
            });
          }
        }
      }
    } else {
      for (var i = 0; i < shapes.length; i++) {
        var snapshot = click.snapshots[i];
        if (snapshot && snapshot.tikzTag) continue;
        if (snapshot && snapshot.captureError) {
          summary.found++;
          summary.skipped++;
          summary.errors.push(snapshot.captureError);
          continue;
        }
        if (isGroupedOrLinkedShape(shapes[i])) {
          summary.found++;
          summary.skipped++;
          summary.errors.push("Grouped or linked targets cannot be replaced safely.");
          continue;
        }
        var shapeMeta = snapshot ? snapshot.meta : null;
        if (shapeMeta) {
          if (shapeMeta.mode === "omml") {
            skippedOmml++;
          } else {
            equationShapes.push({ shape: shapes[i], meta: shapeMeta, snapshot: snapshot });
          }
          continue;
        }
        var frameText = shapeText(shapes[i]);
        if (frameText && hasDelimitedLatexCue(frameText)) {
          var frame = shapes[i].TextFrame.TextRange;
          pendingTextScans.push({
            source: { selection: frame, full: frame, shape: shapes[i], start: 0, length: frameText.length, slide: shapeSlide(shapes[i]), snapshot: snapshot },
            scanText: frameText,
            mode: "delimited",
            offset: 0
          });
        }
      }
    }

    if (equationShapes.length === 0 && pendingTextScans.length === 0) {
      if (skippedOmml > 0 && summary.errors.length === 0) {
        g_lastToggleSummary = summary;
        notifyEqnTide({ code: "omml_unsupported_in_slides", level: "info", message: "Native OMML equations are not supported in WPS Slides." });
      } else {
        reportSummary(summary);
      }
      return;
    }

    var finished = false;
    function finish() {
      if (finished) return;
      finished = true;
      equationShapes.length = 0;
      pendingTextScans.length = 0;
      if (action.terminal && action.phase !== "completed") {
        summary.sourceConflict = true;
        summary.errors.push("Source conflict: the original presentation changed or the action was cancelled.");
      }
      if (g_currentBatchAction === action) {
        g_currentBatchAction = null;
        g_toggleBatchActive = false;
      }
      action.hold = false;
      action.cancelBatch = null;
      finishOfficeAction(action, "completed", false);
      reportSummary(summary);
    }

    function convertText(textSources) {
      if ((summary.recoveryRequired || summary.sourceConflict)) { finish(); return; }
      if (textSources.length === 0) {
        finish();
        return;
      }
      var textItems = [];
      textSources.forEach(function (entry) { entry.source.actionContext = action; });
      for (var sIdx = 0; sIdx < textSources.length; sIdx++) {
        var entry = textSources[sIdx];
        var fallbackFontPt = getSlideFontSize(entry.source.selection, entry.source.shape);
        var ordered = entry.matches.slice().sort(function (left, right) { return right.start - left.start; });
        for (var mIdx = 0; mIdx < ordered.length; mIdx++) {
          var match = ordered[mIdx];
          var matchFontPt = fallbackFontPt;
          try {
            var spanRange = charactersRange(entry.source.full, match.start, match.end - match.start);
            matchFontPt = getSlideFontSize(spanRange, entry.source.shape);
          } catch (_) {}
          textItems.push({
            id: String(textItems.length),
            data: match.isDisplay ? match.latex : match.raw,
            from: "latex",
            to: "picture",
            font_pt: matchFontPt,
            source: entry.source,
            match: match,
            selectPlaced: false
          });
        }
      }
      if (textItems.length === 1 && equationShapes.length === 0) textItems[0].selectPlaced = true;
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
            if (chunkError.strictError) {
              summary.sourceConflict = true;
              return false;
            }
            return;
          }
          for (var cIdx2 = 0; cIdx2 < chunk.length; cIdx2++) {
            var chunkEntry = chunk[cIdx2];
            applyConvertedLatexResult(chunkEntry.item, resultsById[chunkEntry.payload.id], summary, actionId);
            if ((summary.recoveryRequired || summary.sourceConflict)) return false;
          }
        },
        function () {
          textItems.length = 0;
          textSources.length = 0;
          finish();
        },
        action
      );
    }

    function convertShapes(textSources) {
      action.hold = true;
      action.cancelBatch = finish;
      g_currentBatchAction = action;
      g_toggleBatchActive = true;
      summary.found += equationShapes.length;
      for (var sourceIndex = 0; sourceIndex < textSources.length; sourceIndex++) summary.found += textSources[sourceIndex].matches.length;
      if (equationShapes.length === 0) {
        convertText(textSources);
        return;
      }
      var selectConvertedBox = equationShapes.length === 1 && textSources.length === 0;
      var directShapes = [];
      var mathmlShapeItems = [];
      for (var sIdx = 0; sIdx < equationShapes.length; sIdx++) {
        var eqEntry = equationShapes[sIdx];
        var shape = eqEntry.shape;
        var meta = eqEntry.meta;
        if (meta.latex) {
          directShapes.push({ shape: shape, meta: meta, latex: meta.latex, snapshot: eqEntry.snapshot });
        } else if (meta.mathml) {
          mathmlShapeItems.push({
            id: String(mathmlShapeItems.length),
            data: meta.mathml,
            from: "mathml",
            to: "latex",
            font_pt: meta.fontPt,
            shape: shape,
            meta: meta, snapshot: eqEntry.snapshot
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
          selectConvertedBox, directShapes[dIdx].snapshot, action
        );
        directShapes[dIdx] = null;
        if ((summary.recoveryRequired || summary.sourceConflict)) break;
      }
      directShapes.length = 0;
      if (summary.recoveryRequired || summary.sourceConflict) {
        mathmlShapeItems.length = 0;
        finish();
        return;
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
            if (chunkError.strictError) {
              summary.sourceConflict = true;
              return false;
            }
            return;
          }
          for (var cIdx2 = 0; cIdx2 < chunk.length; cIdx2++) {
            var entry = chunk[cIdx2];
            var res = resultsById[entry.payload.id];
            if (!res || !res.ok || res.status !== 200) {
              summary.skipped++;
              var status = res ? res.status : 0;
              var errText = (res && res.error) || "conversion failed";
              summary.errors.push("Bridge error " + status + ": " + errText);
              continue;
            }
            var resolvedLatex = res.result ? String(res.result) : "";
            applyEquationShapeToLatex(entry.item.shape, entry.item.meta, resolvedLatex, summary, actionId, selectConvertedBox, entry.item.snapshot, action);
            if ((summary.recoveryRequired || summary.sourceConflict)) return false;
          }
        },
        function () {
          mathmlShapeItems.length = 0;
          convertText(textSources);
        },
        action
      );
    }

    ensureBridgeRunning(guardOfficeCallback(action, function () {
      if (pendingTextScans.length === 0) {
        convertShapes([]);
        return;
      }
      var scanMatches = new Array(pendingTextScans.length);
      var scanErrors = new Array(pendingTextScans.length);
      runWithConcurrency(pendingTextScans, MAX_ANALYZE_CONCURRENCY, function (scan, index, next) {
        var analyzeOptions = { mode: scan.mode, caret_utf16: scan.caret_utf16 };
        if (typeof scan.selectionStartUtf16 === "number" && typeof scan.selectionEndUtf16 === "number") {
          analyzeOptions.selection_start_utf16 = scan.selectionStartUtf16;
          analyzeOptions.selection_end_utf16 = scan.selectionEndUtf16;
        }
        analyzeLatexRemote(scan.scanText, analyzeOptions, guardOfficeCallback(action, function (err, analysis) {
          if (err) {
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "analyze_latex",
              message: err,
              context_preview: scan.selectedText || scan.scanText
            });
            scanErrors[index] = "LaTeX analysis failed: " + err;
            next();
            return;
          }
          validateSlideSource(scan.source.snapshot);
          var matches = [];
          var selectedText = typeof scan.selectedText === "string" ? scan.selectedText : scan.scanText;
          if (scan.mode === "caret") {
            if (typeof analysis.enclosing_index === "number" && analysis.matches[analysis.enclosing_index]) {
              matches = [normalizeLatexMatch(analysis.matches[analysis.enclosing_index], 0)];
            }
          } else if (scan.mode === "bare_check") {
            if (analysis && analysis.is_bare_latex) {
              matches = [{
                start: scan.offset,
                end: scan.offset + selectedText.length,
                raw: selectedText,
                latex: selectedText.trim(),
                isDisplay: false
              }];
            }
          } else {
            matches = analysis.matches.map(function (item) {
              return normalizeLatexMatch(item, scan.offset);
            });
            if (matches.length === 0 && scan.allowBareFallback && analysis && analysis.is_bare_latex) {
              matches = [{
                start: scan.offset,
                end: scan.offset + selectedText.length,
                raw: selectedText,
                latex: selectedText.trim(),
                isDisplay: false
              }];
            }
          }
          if (matches.length > 0) {
            scanMatches[index] = { source: scan.source, matches: matches };
          }
          next();
        }));
      }, function () {
        var textSources = [];
        for (var idx = 0; idx < pendingTextScans.length; idx++) {
          if (scanErrors[idx]) summary.errors.push(scanErrors[idx]);
          if (scanMatches[idx]) textSources.push(scanMatches[idx]);
        }
        scanMatches.length = 0;
        scanErrors.length = 0;
        pendingTextScans.length = 0;
        if (equationShapes.length === 0 && textSources.length === 0) {
          if (summary.errors.length > 0) {
            notifyEqnTide({ code: "toggle_unsupported_formula", level: "warning", message: "Skipped an unsupported formula or equation.", detail: summary.errors.slice(0, 3).join("\n") });
          } else if (skippedOmml > 0) {
            g_lastToggleSummary = summary;
            notifyEqnTide({ code: "omml_unsupported_in_slides", level: "info", message: "Native OMML equations are not supported in WPS Slides." });
          } else {
            reportSummary(summary);
          }
          return;
        }
        convertShapes(textSources);
      });
    }), action);
  } catch (err) {
    finishOfficeAction(action, "failed", true);
    var errMsg = err && err.message ? err.message : String(err);
    wpsLog("ToggleLatex error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "toggle_tex",
      stage: "toggle_prepare",
      message: errMsg
    });
    notifyEqnTide({ code: "toggle_error", level: "error", message: "Toggle LaTeX failed.", detail: errMsg });
  } finally {
    settleToggleAction(action);
  }
}

// ---------------------------------------------------------------------------
// 4. Batch Converter
// ---------------------------------------------------------------------------


EqnTideModules.register("toggle", "conversion");
