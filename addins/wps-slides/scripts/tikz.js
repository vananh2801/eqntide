// Insert and replace TikZ pictures on the slide captured at click time.

function addSlideTikzImage(slide, image, left, top) {
  var shape = addSizedSlidePicture(slide, image.path, left, top, image.width, image.height);
  shape.AlternativeText = image.tag;
  if (readTikzTag(shape) !== image.tag) throw new Error("The host could not verify the TikZ image metadata.");
  return shape;
}

function captureSlideTikzInsert(action) {
  var anchor = captureInsertContext();
  action.kind = "tikz";
  action.slide = anchor.slide;
  action.tikzWidth = slideSize().width / 3;
  action.left = anchor.left;
  action.top = anchor.top;
}

function InsertTikz(captured) {
  var action = beginOfficeAction("insert", captured);
  if (!action) return;
  try {
    if (!action.kind) captureSlideTikzInsert(action);
    if (!action.slide) throw new Error("Open a presentation slide before inserting a TikZ image.");
    startTikzSession(action, { data: "", format: "tikz", width: action.tikzWidth }, function (image) {
      var center = slideCenterCoords(image.width, image.height);
      var left = typeof action.left === "number" && isFinite(action.left) ? action.left : center.left;
      var top = typeof action.top === "number" && isFinite(action.top) ? action.top : center.top;
      var picture = withSlideMutation(action, function () {
        return addSlideTikzImage(action.slide, image, left, top);
      });
      try { picture.Select(); } catch (_) {}
    });
  } catch (error) {
    failOfficeAction(action, error.message || String(error));
  }
}

function EditTikz(captured) {
  var action = beginOfficeAction("edit", captured);
  if (!action) return;
  action.kind = "tikz";
  try {
    var selection = captured ? captured.clickSelection : captureEditSelection();
    var snapshot = selection.type === PP_SELECTION_SHAPES && selection.shapes.length === 1
      ? selection.snapshots[0] : null;
    if (!snapshot || !snapshot.tikzTag) {
      rejectTikzEditSelection(action);
      return;
    }
    editSlideTikz(action, snapshot);
  } catch (error) {
    failOfficeAction(action, error.message || String(error));
  }
}

function editSlideTikz(action, snapshot) {
  action.kind = "tikz";
  if (snapshot.captureError) throw new Error(snapshot.captureError);
  validateSlideSource(snapshot);
  action.slide = snapshot.slide;
  action.replaceShape = snapshot.shape;
  action.sourceSnapshot = snapshot;
  requireReplaceableSlideShape(action.slide, action.replaceShape);
  startTikzSession(action, { data: snapshot.tikzTag, format: "tikz_tag", width: snapshot.shape.Width }, function (image) {
    var picture = withSlideMutation(action, function () {
      return addSlideTikzImage(action.slide, image, action.replaceShape.Left, action.replaceShape.Top);
    });
    try { picture.Select(); } catch (_) {}
  });
}

function captureSlideTikzPicture(action, shape, snapshot) {
  var tag = snapshot.tikzTag;
  return { data: tag, format: "tikz_tag", tag: tag, apply: function (code) {
    if (snapshot.captureError) throw new Error(snapshot.captureError);
    withSlideMutation({ slide: snapshot.slide, replaceShape: shape, sourceSnapshot: snapshot, actionContext: action },
      function () {
        return addSlideSourceTextbox(snapshot.slide, code, shape.Left, shape.Top,
          shape.Width, DEFAULT_SLIDE_FONT_PT, shape.Height);
      });
  } };
}

function captureSlideTikzScan(action, snapshot, offset, length, caret) {
  if (!snapshot || snapshot.captureError || snapshot.tikzTag || snapshot.meta || !snapshot.text) return null;
  var text = snapshot.text.slice(offset, offset + length);
  if (!/\\begin\s*\{tikzpicture\}/.test(text)) return null;
  return { text: text, caret: caret, prepare: function (matches) {
    validateSlideSource(snapshot);
    if (caret !== null) {
      var paragraphStart = Math.max(text.lastIndexOf("\r", caret - 1), text.lastIndexOf("\n", caret - 1)) + 1;
      var nextBreak = text.slice(caret).search(/[\r\n]/);
      var paragraphEnd = nextBreak < 0 ? text.length : caret + nextBreak;
      matches = matches.filter(function (match) {
        return match.utf16_start < paragraphEnd && match.utf16_end > paragraphStart;
      });
    }
    return matches.map(function (match) {
      return { code: match.code, apply: function (image) {
        validateSlideSource(snapshot);
        var shape = snapshot.shape;
        var full = shape.TextFrame.TextRange;
        var start = offset + match.utf16_start;
        var end = offset + match.utf16_end;
        var target = charactersRange(full, start, end - start);
        if (target.Text !== match.raw) throw new Error("Source conflict: the original TikZ text changed.");
        if (/[\u0001\u0002\ufffc]/.test(target.Text)) throw new Error("The TikZ text overlaps a slide object.");
        var bounds = boundOf(target, shape);
        var ctx = { slide: snapshot.slide, sourceSnapshot: snapshot, actionContext: action };
        var remaining = snapshot.text.slice(0, start) + snapshot.text.slice(end);
        if (snapshot.type === 17 && !remaining.trim()) {
          ctx.replaceShape = shape;
        } else {
          ctx.sourceShape = shape;
          var replacer = spanReplacer(full, start, match.raw);
          ctx.removeSpan = replacer.removeSpan;
          ctx.restoreSpan = replacer.restoreSpan;
          ctx.recoverySnapshot = replacer.recoverySnapshot;
        }
        withSlideMutation(ctx, function () {
          return addSlideTikzImage(snapshot.slide, image, bounds.left, bounds.top);
        });
        snapshot.text = remaining;
      } };
    });
  } };
}

function ToggleTikz(captured) {
  var action = beginOfficeAction("toggle_tikz", captured);
  if (!action) return;
  try {
    var selection = action.clickSelection || captureEditSelection();
    var pictures = [];
    var scans = [];
    for (var index = 0; index < selection.shapes.length; index++) {
      var snapshot = selection.snapshots[index];
      if (snapshot && snapshot.tikzTag) pictures.push(captureSlideTikzPicture(action, selection.shapes[index], snapshot));
    }
    if (!pictures.length) {
      if (selection.text && selection.text.snapshot && selection.text.snapshot.text) {
        var selectedText = selection.text;
        var scan = selectedText.length > 0
          ? captureSlideTikzScan(action, selectedText.snapshot, selectedText.start, selectedText.length, null)
          : captureSlideTikzScan(action, selectedText.snapshot, 0, selectedText.snapshot.text.length, selectedText.start);
        if (scan) scans.push(scan);
      } else {
        selection.snapshots.forEach(function (snapshot) {
          var scan = snapshot && captureSlideTikzScan(action, snapshot, 0, snapshot.text.length, null);
          if (scan) scans.push(scan);
        });
      }
    }
    runTikzToggle(action, pictures, scans);
  } catch (error) {
    failOfficeAction(action, error.message || String(error));
  }
}

EqnTideModules.register("tikz", "toggle");
