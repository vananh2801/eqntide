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
      fontPt = getSlideFontSize(text.selection, text.shape);
    }
  } else {
    var shapes = selectedShapes(selection);
    if (shapes.length > 0) {
      ctx.slide = shapeSlide(shapes[0]) || ctx.slide;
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
    ctx = beginOfficeAction("insert", ctx || captureInsertContext());
    if (!ctx) return;
    actionId = ctx.actionId;
    ctx.operation = "insert";
    if (!ctx.slide) {
      finishOfficeAction(ctx, "failed", false);
      notifyEqnTide({ code: "no_active_slide", level: "info", message: "Open a presentation slide before editing equations." });
      return;
    }
    var fontPt = ctx.fontPt;
    ensureBridgeRunning(function () {
      if (!actionIsCurrent(ctx)) return;
      openSessionAndWait({
        action_id: actionId,
        source_app: SOURCE_APP,
        operation: "insert",
        data: "",
        format: "auto",
        target_mode: "mathtype",
        font_pt: fontPt
      }, ctx);
    }, ctx);
  } catch (err) {
    finishOfficeAction(ctx, "failed", true);
    var errMsg = err && err.message ? err.message : String(err);
    wpsLog("InsertEquation error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "insert",
      stage: "insert_prepare",
      message: errMsg
    });
    notifyEqnTide({ code: "insert_failed", level: "error", message: "Failed to insert equation.", detail: errMsg });
  }
}

// ---------------------------------------------------------------------------
// 2. Edit Equation
// ---------------------------------------------------------------------------

/** Replace a delimited LaTeX span inside `full` for in-place convert flows. */
function spanReplacer(full, start, raw) {
  var initialFull = full;
  var parent = full.Parent;
  var shape = parent && parent.TextFrame ? parent : (parent && parent.Parent);
  if (!shape || !shape.TextFrame) throw new Error("The source text container is unavailable.");
  // Read fresh wrappers after every host mutation; a retained TextRange can be stale.
  full = {
    Characters: function (position, length) { return shape.TextFrame.TextRange.Characters(position, length); },
    InsertAfter: function (text) { return shape.TextFrame.TextRange.InsertAfter(text); }
  };
  Object.defineProperty(full, "Text", { get: function () { return shape.TextFrame.TextRange.Text; } });
  var original = String(full.Text || "");
  if (original.slice(start, start + raw.length) !== raw) throw new Error("The source text changed before replacement.");
  var prefix = original.slice(0, start);
  var suffix = original.slice(start + raw.length);
  var runEntries = [];
  var paragraphs = [];
  if (!shape || !shape.TextFrame2 || !shape.TextFrame2.ThreeD || Number(shape.TextFrame2.ThreeD.Visible) !== 0) {
    throw new Error("The host cannot verify text effects for safe recovery.");
  }
  function advancedRange(offset, length) {
    return shape.TextFrame2.TextRange.Characters(start + offset + 1, length);
  }
  function collectRunsFrom(textRange, cuts) {
    if (!textRange || typeof textRange.Runs !== "function") return false;
    try {
      var runs = null;
      try { runs = textRange.Runs(start + 1, raw.length); } catch (_) {}
      if (!runs || typeof runs.Count !== "number") runs = textRange.Runs();
      if (!runs || typeof runs.Count !== "number" || runs.Count < 1) return false;
      var spanStart1 = start + 1;
      var spanEnd1 = spanStart1 + raw.length;
      for (var rIdx = 1; rIdx <= runs.Count; rIdx++) {
        var run = runs.Item(rIdx);
        var rStart = Number(run && run.Start);
        var rLen = Number(run && run.Length);
        if (!isFinite(rStart) || !isFinite(rLen) || rLen <= 0) return false;
        var rEnd = rStart + rLen;
        if (rEnd <= spanStart1 || rStart >= spanEnd1) continue;
        cuts[Math.max(0, rStart - spanStart1)] = true;
        cuts[Math.min(raw.length, rEnd - spanStart1)] = true;
      }
      return true;
    } catch (_) {
      return false;
    }
  }
  function buildInitialIntervals() {
    var cuts = Object.create(null);
    cuts[0] = true;
    cuts[raw.length] = true;
    var hasRuns = collectRunsFrom(shape.TextFrame.TextRange, cuts) || collectRunsFrom(initialFull, cuts);
    if (hasRuns && shape.TextFrame2 && shape.TextFrame2.TextRange) {
      collectRunsFrom(shape.TextFrame2.TextRange, cuts);
    }
    if (!hasRuns) {
      var fallbackIntervals = [];
      for (var charIdx = 0; charIdx < raw.length; charIdx++) {
        fallbackIntervals.push({ offset: charIdx, length: 1 });
      }
      return fallbackIntervals;
    }
    var points = Object.keys(cuts).map(Number).sort(function (left, right) { return left - right; });
    var intervals = [];
    for (var pIdx = 0; pIdx + 1 < points.length; pIdx++) {
      if (points[pIdx + 1] > points[pIdx]) {
        intervals.push({ offset: points[pIdx], length: points[pIdx + 1] - points[pIdx] });
      }
    }
    return intervals;
  }
  function captureRunInterval(offset, length) {
    var runRange = charactersRange(full, start + offset, length);
    requireNoSlideActions(runRange);
    try {
      var fontSnapshot = captureSlideFont(runRange, advancedRange(offset, length));
      runEntries.push({ offset: offset, length: length, font: fontSnapshot });
    } catch (captureErr) {
      if (length <= 1) throw captureErr;
      var half = length >> 1;
      captureRunInterval(offset, half);
      captureRunInterval(offset + half, length - half);
    }
  }
  var initialIntervals = buildInitialIntervals();
  for (var iIdx = 0; iIdx < initialIntervals.length; iIdx++) {
    captureRunInterval(initialIntervals[iIdx].offset, initialIntervals[iIdx].length);
  }
  function paragraphHasBullet(format) {
    if (!format || !format.Bullet) return true;
    var bullet = format.Bullet;
    if (Number(bullet.Type) !== 0) return true;
    try {
      if (bullet.Visible === -1 || bullet.Visible === true || Number(bullet.Visible) === 1) return true;
    } catch (_) {}
    return false;
  }
  if (/[\r\n]/.test(original)) {
    var targetParaChar = charactersRange(full, start, 1);
    if (!targetParaChar.ParagraphFormat) throw new Error("The host cannot capture paragraph formatting safely.");
    if (paragraphHasBullet(targetParaChar.ParagraphFormat)) {
      throw new Error("Multiline bulleted text cannot be recovered safely.");
    }
  }
  if (/[\r\n]/.test(raw)) {
    for (var pChar = 0; pChar <= raw.length; pChar++) {
      if (pChar === raw.length && (!suffix || !/[\r\n]$/.test(raw))) break;
      if (pChar === 0 || /[\r\n]/.test(raw.charAt(pChar - 1))) {
        var paraChar = charactersRange(full, start + pChar, 1);
        requireNoSlideActions(paraChar);
        if (!paraChar.ParagraphFormat) throw new Error("The host cannot capture paragraph formatting safely.");
        var format = paraChar.ParagraphFormat;
        if (paragraphHasBullet(format)) throw new Error("Multiline bulleted text cannot be recovered safely.");
        paragraphs.push({ offset: pChar, values: slideFormatSnapshot(format, ["Alignment", "BaseLineAlignment", "FarEastLineBreakControl",
          "HangingPunctuation", "LineRuleAfter", "LineRuleBefore", "LineRuleWithin", "SpaceAfter", "SpaceBefore", "SpaceWithin", "TextDirection", "WordWrap"]),
          bullet: { Type: 0 } });
      }
    }
  }
  if (suffix && /[\r\n]$/.test(raw)) {
    requireNoSlideActions(charactersRange(full, start + raw.length, 1));
  }
  return {
    recoverySnapshot: { start: start, text: original, raw: raw, runs: runEntries, paragraphs: paragraphs },
    removeSpan: function () {
      if (String(full.Text || "") !== original) throw new Error("The source text changed before replacement.");
      var range = charactersRange(full, start, raw.length);
      range.Delete();
      if (String(full.Text || "") !== prefix + suffix) throw new Error("The selected text was not removed completely.");
    },
    restoreSpan: function () {
      var current = String(full.Text || "");
      if (current === original && runEntries.every(function (entry) {
        return slideFontMatches(captureSlideFont(charactersRange(full, start + entry.offset, entry.length), advancedRange(entry.offset, entry.length)), entry.font);
      })) return;
      if (current.slice(0, start) !== prefix || current.slice(current.length - suffix.length) !== suffix || current.length < prefix.length + suffix.length) {
        throw new Error("The source text boundary could not be verified for recovery.");
      }
      var changedLength = current.length - prefix.length - suffix.length;
      if (current !== original) {
        if (changedLength > 0) charactersRange(full, start, changedLength).Text = raw;
        else insertTextAt(full, start, raw);
      }
      for (var index = 0; index < runEntries.length; index++) {
        var runEntry = runEntries[index];
        restoreSlideFont(charactersRange(full, start + runEntry.offset, runEntry.length), runEntry.font, advancedRange(runEntry.offset, runEntry.length));
      }
      for (var paragraphIndex = 0; paragraphIndex < paragraphs.length; paragraphIndex++) {
        var paragraph = paragraphs[paragraphIndex];
        var format = charactersRange(full, start + paragraph.offset, 1).ParagraphFormat;
        restoreSlideFormat(format, paragraph.values);
        if (paragraph.bullet && format.Bullet) restoreSlideFormat(format.Bullet, paragraph.bullet);
      }
      if (String(full.Text || "") !== original) throw new Error("The source text could not be restored.");
      for (var verifyIndex = 0; verifyIndex < runEntries.length; verifyIndex++) {
        var verifyEntry = runEntries[verifyIndex];
        if (!slideFontMatches(captureSlideFont(charactersRange(full, start + verifyEntry.offset, verifyEntry.length), advancedRange(verifyEntry.offset, verifyEntry.length)), verifyEntry.font)) {
          throw new Error("The source formatting could not be restored.");
        }
      }
    }
  };
}

/** Delete a text box whose only content was the converted LaTeX span. */
function dropEmptyTextbox(shape, full) {
  try {
    if (shape) full = shape.TextFrame.TextRange;
    if (shape && !readMeta(shape) && String(full.Text || "").replace(/\s+/g, "") === "") shape.Delete();
  } catch (_) {}
}

function captureSlideSourceSafe(shape) {
  try {
    return captureSlideSource(shape);
  } catch (error) {
    return {
      shape: shape,
      slide: null,
      meta: null,
      tikzTag: readTikzTag(shape),
      text: "",
      captureError: error && error.message ? error.message : String(error)
    };
  }
}

function captureEditSelection() {
  var selection = getSelection();
  var type = selectionType(selection);
  var shapes = selectedShapes(selection);
  var text = type === PP_SELECTION_TEXT ? textContext(selection) : null;
  var snapshots = shapes.map(captureSlideSourceSafe);
  if (text && text.shape) {
    var matchedIndex = shapes.indexOf(text.shape);
    text.snapshot = matchedIndex >= 0 ? snapshots[matchedIndex] : captureSlideSourceSafe(text.shape);
    text.originalText = String(text.full.Text || "");
  }
  return { pres: getPresentation(), type: type, shapes: shapes, snapshots: snapshots, text: text };
}

function EditEquation(captured) {
  wpsLog("EditEquation clicked");
  var actionId = newActionId();
  var ctx = null;
  try {
    captured = captured || captureEditSelection();
    var shapes = captured.shapes || [];
    var snapshots = captured.snapshots || [];
    ctx = beginOfficeAction("edit", captured.actionContext || { slide: currentSlide(), actionId: actionId });
    if (!ctx) return;
    actionId = ctx.actionId;

    if (!ctx.slide) {
      ctx.slide = currentSlide() || (captured.text && captured.text.slide) || (shapes.length > 0 && shapeSlide(shapes[0])) || null;
    }
    if (!ctx.slide) {
      finishOfficeAction(ctx, "failed", false);
      notifyEqnTide({ code: "no_active_slide", level: "info", message: "Open a presentation slide before editing equations." });
      return;
    }

    if (shapes.length > 1) {
      finishOfficeAction(ctx, "failed", false);
      notifyEqnTide({ code: "edit_multiple_selected", level: "info", message: "Multiple objects are selected. Select a single EqnTide equation picture to edit." });
      return;
    }

    if (shapes.length === 1 && isGroupedOrLinkedShape(shapes[0])) {
      throw new Error("Grouped or linked targets cannot be replaced safely.");
    }

    var singleSnapshot = shapes.length === 1 ? snapshots[0] : null;
    if (singleSnapshot && singleSnapshot.tikzTag) {
      editSlideTikz(ctx, singleSnapshot);
      return;
    }
    if (singleSnapshot && singleSnapshot.meta) {
      ctx.sourceSnapshot = singleSnapshot;
      if (ctx.sourceSnapshot.captureError) throw new Error(ctx.sourceSnapshot.captureError);
      validateSlideSource(ctx.sourceSnapshot);
      var meta = ctx.sourceSnapshot.meta;
      if (meta.mode === "omml") {
        finishOfficeAction(ctx, "failed", false);
        notifyEqnTide({ code: "omml_unsupported_in_slides", level: "info", message: "Native OMML equations are not supported in WPS Slides." });
        return;
      }
      var data = meta.mathml || meta.latex;
      if (!data) {
        finishOfficeAction(ctx, "failed", false);
        notifyEqnTide({ code: "edit_invalid_picture_metadata", level: "info", message: "The selected picture does not contain EqnTide equation metadata." });
        return;
      }
      var targetShape = shapes[0];
      ctx.slide = shapeSlide(targetShape);
      requireReplaceableSlideShape(ctx.slide, targetShape);
      var format = meta.mathml ? "mathml" : "latex";
      ctx.left = targetShape.Left;
      ctx.top = targetShape.Top;
      ctx.replaceShape = targetShape;
      ctx.mathml = meta.mathml;
      ctx.latex = meta.latex;
      ctx.fontPt = meta.fontPt;
      ensureBridgeRunning(function () {
        if (!actionIsCurrent(ctx)) return;
        openSessionAndWait({
          action_id: actionId,
          source_app: SOURCE_APP,
          operation: "edit",
          data: data,
          format: format,
          target_mode: "mathtype",
          font_pt: meta.fontPt
        }, ctx);
      }, ctx);
      return;
    }

    if (singleSnapshot && singleSnapshot.captureError) {
      throw new Error(singleSnapshot.captureError);
    }

    if (shapes.length === 1 && isGroupedOrLinkedShape(shapes[0])) {
      throw new Error("Grouped or linked targets cannot be replaced safely.");
    }

    finishOfficeAction(ctx, "failed", false);
    notifyEqnTide({ code: "edit_select_single_equation", level: "info", message: "Select a single EqnTide equation picture to edit. To convert LaTeX text, use Toggle LaTeX." });
  } catch (err) {
    if (ctx && ctx.kind === "tikz") {
      failOfficeAction(ctx, err.message || String(err));
      return;
    }
    finishOfficeAction(ctx, "failed", true);
    var errMsg = err && err.message ? err.message : String(err);
    wpsLog("EditEquation error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "edit",
      stage: "edit_prepare",
      message: errMsg
    });
    notifyEqnTide({ code: "edit_failed", level: "error", message: "Failed to edit equation.", detail: errMsg });
  }
}

// ---------------------------------------------------------------------------
// 3. Toggle LaTeX
// ---------------------------------------------------------------------------


EqnTideModules.register("editing", "session");
