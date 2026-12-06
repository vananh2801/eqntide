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
      alert("Open a presentation slide before inserting equations.");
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
    alert("Failed to insert EqnTide equation: " + errMsg);
  }
}

// ---------------------------------------------------------------------------
// 2. Edit Equation
// ---------------------------------------------------------------------------

/** Replace a delimited LaTeX span inside `full` for in-place convert flows. */
function spanReplacer(full, start, raw) {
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
  var fonts = [];
  var paragraphs = [];
  if (!shape || !shape.TextFrame2 || !shape.TextFrame2.ThreeD || Number(shape.TextFrame2.ThreeD.Visible) !== 0) {
    throw new Error("The host cannot verify text effects for safe recovery.");
  }
  function advancedCharacter(index) { return shape.TextFrame2.TextRange.Characters(start + index + 1, 1); }
  for (var index = 0; index <= raw.length; index++) {
    if (index === raw.length && (!suffix || !/[\r\n]$/.test(raw))) break;
    var character = charactersRange(full, start + index, 1);
    requireNoSlideActions(character);
    if (index < raw.length) fonts.push(captureSlideFont(character, advancedCharacter(index)));
    if (/[\r\n]/.test(raw) && (index === 0 || /[\r\n]/.test(raw.charAt(index - 1)))) {
      if (!character.ParagraphFormat) throw new Error("The host cannot capture paragraph formatting safely.");
      var format = character.ParagraphFormat;
      if (!format.Bullet || Number(format.Bullet.Type) !== 0) throw new Error("Multiline bulleted text cannot be recovered safely.");
      paragraphs.push({ offset: index, values: slideFormatSnapshot(format, ["Alignment", "BaseLineAlignment", "FarEastLineBreakControl",
        "HangingPunctuation", "LineRuleAfter", "LineRuleBefore", "LineRuleWithin", "SpaceAfter", "SpaceBefore", "SpaceWithin", "TextDirection", "WordWrap"]),
        bullet: { Type: 0 } });
    }
  }
  return {
    recoverySnapshot: { start: start, text: original, raw: raw, fonts: fonts, paragraphs: paragraphs },
    removeSpan: function () {
      if (String(full.Text || "") !== original) throw new Error("The source text changed before replacement.");
      var range = charactersRange(full, start, raw.length);
      range.Delete();
      if (String(full.Text || "") !== prefix + suffix) throw new Error("The selected text was not removed completely.");
    },
    restoreSpan: function () {
      var current = String(full.Text || "");
      if (current === original && fonts.every(function (font, index) {
        return slideFontMatches(captureSlideFont(charactersRange(full, start + index, 1), advancedCharacter(index)), font);
      })) return;
      if (current.slice(0, start) !== prefix || current.slice(current.length - suffix.length) !== suffix || current.length < prefix.length + suffix.length) {
        throw new Error("The source text boundary could not be verified for recovery.");
      }
      var changedLength = current.length - prefix.length - suffix.length;
      if (current !== original) {
        if (changedLength > 0) charactersRange(full, start, changedLength).Text = raw;
        else insertTextAt(full, start, raw);
      }
      for (var index = 0; index < fonts.length; index++) restoreSlideFont(charactersRange(full, start + index, 1), fonts[index], advancedCharacter(index));
      for (var paragraphIndex = 0; paragraphIndex < paragraphs.length; paragraphIndex++) {
        var paragraph = paragraphs[paragraphIndex];
        var format = charactersRange(full, start + paragraph.offset, 1).ParagraphFormat;
        restoreSlideFormat(format, paragraph.values);
        if (paragraph.bullet && format.Bullet) restoreSlideFormat(format.Bullet, paragraph.bullet);
      }
      if (String(full.Text || "") !== original) throw new Error("The source text could not be restored.");
      for (var verifyIndex = 0; verifyIndex < fonts.length; verifyIndex++) {
        if (!slideFontMatches(captureSlideFont(charactersRange(full, start + verifyIndex, 1), advancedCharacter(verifyIndex)), fonts[verifyIndex])) {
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
      alert("Open a presentation slide before editing equations.");
      return;
    }

    if (shapes.length > 1) {
      var equationShapeCount = 0;
      for (var i = 0; i < shapes.length; i++) {
        if (snapshots[i] && snapshots[i].meta) equationShapeCount++;
      }
      finishOfficeAction(ctx, "failed", false);
      alert(equationShapeCount > 1
        ? "Multiple equations are selected. Select a single EqnTide equation to edit."
        : "Multiple objects are selected. Select a single EqnTide equation to edit.");
      return;
    }

    var singleSnapshot = shapes.length === 1 ? snapshots[0] : null;
    if (singleSnapshot && singleSnapshot.meta) {
      ctx.sourceSnapshot = singleSnapshot;
      if (ctx.sourceSnapshot.captureError) throw new Error(ctx.sourceSnapshot.captureError);
      validateSlideSource(ctx.sourceSnapshot);
      var meta = ctx.sourceSnapshot.meta;
      if (meta.mode === "omml") {
        finishOfficeAction(ctx, "failed", false);
        alert("Editing native OMML equations is not supported in WPS Slides.");
        return;
      }
      var data = meta.mathml || meta.latex;
      if (!data) {
        finishOfficeAction(ctx, "failed", false);
        alert("Selected picture does not contain EqnTide equation metadata.");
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
    alert("Select a single EqnTide equation picture to edit. Editing native OMML is not supported in WPS Slides; to convert LaTeX text, use Toggle LaTeX.");
  } catch (err) {
    finishOfficeAction(ctx, "failed", true);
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
