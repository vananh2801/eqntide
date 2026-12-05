// wps-slides: editing responsibilities.

function charactersRange(full, start, length) {
  return full.Characters(start + 1, length);
}

function insertTextAt(full, position, text) {
  var length = 0;
  try { length = String(full.Text || "").length; } catch (_) {}
  if (position >= length) {
    full.InsertAfter(text);
  } else {
    charactersRange(full, position, 1).InsertBefore(text);
  }
}

// ---------------------------------------------------------------------------
// 1. Insert Equation
// ---------------------------------------------------------------------------

function captureInsertContext() {
  var selection = getSelection();
  var ctx = { slide: currentSlide() };
  var fontPt = DEFAULT_SLIDE_FONT_PT;
  if (selectionType(selection) === PP_SELECTION_TEXT) {
    var text = textContext(selection);
    if (text) {
      ctx.slide = text.slide || ctx.slide;
      var bounds = boundOf(text.selection, text.shape);
      ctx.left = bounds.left;
      ctx.top = bounds.top;
      fontPt = getSlideFontSize(text.selection);
    }
  } else {
    var shapes = selectedShapes(selection);
    if (shapes.length > 0) {
      ctx.slide = shapeSlide(shapes[0]);
      try {
        ctx.left = shapes[0].Left;
        ctx.top = shapes[0].Top;
      } catch (_) {}
    }
  }
  ctx.fontPt = fontPt;
  return ctx;
}

function InsertEquation(ctx) {
  wpsLog("InsertEquation clicked");
  var actionId = newActionId();
  try {
    cancelPendingSession();
    ctx = ctx || captureInsertContext();
    ctx.actionId = actionId;
    ctx.operation = "insert";
    var fontPt = ctx.fontPt;
    ensureBridgeRunning(function () {
      getTargetMode(function (mode) {
        openSessionAndWait({
          action_id: actionId,
          source_app: SOURCE_APP,
          operation: "insert",
          data: "",
          format: "auto",
          target_mode: mode,
          font_pt: fontPt
        }, ctx);
      });
    });
  } catch (err) {
    var errMsg = err && err.message ? err.message : String(err);
    wpsLog("InsertEquation error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "insert",
      stage: "insert_prepare",
      message: errMsg
    });
    alert("Failed to insert EqnTide equation: " + errMsg);
  }
}

// ---------------------------------------------------------------------------
// 2. Edit Equation
// ---------------------------------------------------------------------------

/** Replace a delimited LaTeX span inside `full` for in-place edit/convert flows. */
function spanReplacer(full, start, raw) {
  return {
    removeSpan: function () {
      var range = charactersRange(full, start, raw.length);
      range.Delete();
    },
    restoreSpan: function () {
      insertTextAt(full, start, raw);
    }
  };
}

/** Delete a text box whose only content was the converted LaTeX span. */
function dropEmptyTextbox(shape, full) {
  try {
    if (shape && !readMeta(shape) && String(full.Text || "").replace(/\s+/g, "") === "") shape.Delete();
  } catch (_) {}
}

function captureEditSelection() {
  var selection = getSelection();
  var type = selectionType(selection);
  return {
    pres: getPresentation(), type: type, shapes: selectedShapes(selection),
    text: type === PP_SELECTION_TEXT ? textContext(selection) : null
  };
}

function EditEquation(captured) {
  wpsLog("EditEquation clicked");
  var actionId = newActionId();
  try {
    cancelPendingSession();
    captured = captured || captureEditSelection();
    var type = captured.type;
    var shapes = captured.shapes;
    var ctx = { slide: currentSlide(), actionId: actionId, operation: "edit" };

    var equationShape = null;
    for (var i = 0; i < shapes.length && !equationShape; i++) {
      if (readMeta(shapes[i])) equationShape = shapes[i];
    }
    var source = captured.text;
    if (!source && shapes.length === 1 && shapes[0].HasTextFrame) {
      var full = shapes[0].TextFrame.TextRange;
      source = { selection: full, full: full, shape: shapes[0], start: 0, length: 0, slide: shapeSlide(shapes[0]) };
    }
    var fullText = "";
    if (source) {
      try { fullText = String(source.full.Text || ""); } catch (_) {}
    }

    function openEditSession(data, format, mode, fontPt) {
      ctx.fontPt = fontPt;
      ensureBridgeRunning(function () {
        function open(sessionMode) {
          openSessionAndWait({
            action_id: actionId,
            source_app: SOURCE_APP,
            operation: "edit",
            data: data,
            format: format,
            target_mode: sessionMode,
            font_pt: fontPt
          }, ctx);
        }
        if (mode) {
          open(mode);
        } else {
          getTargetMode(open);
        }
      });
    }

    function editEquationShape(targetShape) {
      var meta = readMeta(targetShape);
      if (meta.mode === "omml") {
        alert("Editing native OMML equations is not supported in WPS Slides.");
        return;
      }
      var data = meta.mathml || meta.latex;
      var format = meta.mathml ? "mathml" : "latex";
      ctx.slide = shapeSlide(targetShape);
      ctx.left = targetShape.Left;
      ctx.top = targetShape.Top;
      ctx.replaceShape = targetShape;
      ctx.mathml = meta.mathml;
      ctx.latex = meta.latex;
      openEditSession(data, format, meta.mode, meta.fontPt);
    }

    if (!source || !fullText) {
      if (equationShape) {
        editEquationShape(equationShape);
      } else {
        alert("Select an EqnTide picture or $...$ LaTeX text. Editing native OMML is not supported in WPS Slides.");
      }
      return;
    }

    ensureBridgeRunning(function () {
      analyzeLatexRemote(fullText, { mode: "caret", caret_utf16: source.start }, function (err, analysis) {
        try {
          if (err) {
            reportClientError({
              action_id: actionId,
              operation: "edit",
              stage: "analyze_latex",
              message: err,
              context_preview: fullText
            });
            alert("Failed to analyze LaTeX in selection: " + err);
            return;
          }
          var matches = analysis.matches.map(function (item) {
            return normalizeLatexMatch(item, 0);
          });
          var latexAtCaret = (typeof analysis.enclosing_index === "number" && matches[analysis.enclosing_index])
            ? matches[analysis.enclosing_index]
            : null;
          if (latexAtCaret) equationShape = null;
          if (equationShape) {
            editEquationShape(equationShape);
            return;
          }
          var match = null;
          if (source.length > 0) {
            var selEnd = source.start + source.length;
            for (var k = 0; k < matches.length; k++) {
              if (matches[k].start >= source.start && matches[k].end <= selEnd) {
                match = matches[k];
                break;
              }
            }
          }
          if (!match) match = latexAtCaret;
          if (!match && source.length === 0 && type === PP_SELECTION_SHAPES && matches.length === 1) {
            match = matches[0];
          }
          if (!match) {
            alert("Select an EqnTide picture or $...$ LaTeX text. Editing native OMML is not supported in WPS Slides.");
            return;
          }
          ctx.slide = source.slide || ctx.slide;
          ctx.latex = match.latex;
          ctx.inlineRange = null;
          var bounds = boundOf(charactersRange(source.full, match.start, match.end - match.start), source.shape);
          ctx.left = bounds.left;
          ctx.top = bounds.top;
          var fontPt = getSlideFontSize(source.selection);
          var replacer = spanReplacer(source.full, match.start, match.raw);
          ctx.removeSpan = function () {
            replacer.removeSpan();
            ctx.inlineRange = charactersRange(source.full, match.start, 0);
          };
          ctx.restoreSpan = replacer.restoreSpan;
          ctx.afterInsert = function (placed) {
            if (!placed.inline) dropEmptyTextbox(source.shape, source.full);
          };
          openEditSession(match.raw, "latex", "", fontPt);
        } catch (cbErr) {
          var cbMsg = cbErr && cbErr.message ? cbErr.message : String(cbErr);
          wpsLog("EditEquation callback error: " + cbMsg);
          reportClientError({
            action_id: actionId,
            operation: "edit",
            stage: "edit_prepare",
            message: cbMsg,
            context_preview: fullText
          });
          alert("Failed to edit EqnTide equation: " + cbMsg);
        }
      });
    });
  } catch (err) {
    var errMsg = err && err.message ? err.message : String(err);
    wpsLog("EditEquation error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "edit",
      stage: "edit_prepare",
      message: errMsg
    });
    alert("Failed to edit EqnTide equation: " + errMsg);
  }
}

// ---------------------------------------------------------------------------
// 3. Toggle LaTeX
// ---------------------------------------------------------------------------


EqnTideModules.register("editing", "session");
