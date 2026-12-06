// wps-docs: formatting responsibilities.

function isValidFontSizePt(size) {
  return typeof size === "number" && isFinite(size) && size >= 1.0 && size <= 200.0;
}

function getDocumentFontSize(range) {
  var candidates = [];
  try {
    if (range && range.Font) candidates.push(Number(range.Font.Size));
  } catch (e) {
    wpsLog("getDocumentFontSize error: " + e);
  }
  try {
    var app = (typeof wps !== "undefined" && wps)
      ? (typeof wps.WpsApplication === "function" ? wps.WpsApplication() : wps.Application)
      : null;
    if (app && app.Selection && app.Selection.Font) {
      candidates.push(Number(app.Selection.Font.Size));
    }
    if (app && app.ActiveDocument && app.ActiveDocument.ActiveWindow &&
        app.ActiveDocument.ActiveWindow.Selection &&
        app.ActiveDocument.ActiveWindow.Selection.Font) {
      candidates.push(Number(app.ActiveDocument.ActiveWindow.Selection.Font.Size));
    }
  } catch (e2) {
    wpsLog("getDocumentFontSize fallback error: " + e2);
  }
  for (var i = 0; i < candidates.length; i++) {
    if (isValidFontSizePt(candidates[i])) return candidates[i];
  }
  return 12.0;
}

// Copy only supported scalar values; host Font objects remain live during import.
function captureContinuationFont(font) {
  var snapshot = {};
  ["Name", "Size", "Bold", "Italic"].forEach(function (property) {
    try {
      var value = font[property];
      if (property === "Name" ? (typeof value === "string" && value.length > 0) :
          property === "Size" ? isValidFontSizePt(value) :
          (value === true || value === false || value === 0 || value === -1 || value === 1)) {
        snapshot[property] = value;
      }
    } catch (_) {}
  });
  return snapshot;
}

function continuationFontForRange(range, editing) {
  try {
    if (!editing) return captureContinuationFont(range.Font);
    var paragraph = range.Paragraphs.Item(1).Range;
    var doc = range.Document;
    var directions = [-1, 1];
    for (var directionIndex = 0; directionIndex < directions.length; directionIndex++) {
      var direction = directions[directionIndex];
      var offset = direction < 0 ? range.Start - 1 : range.End;
      while (offset >= paragraph.Start && offset < paragraph.End) {
        var candidate = rangeInSourceStory(doc, range, offset, offset + 1);
        if (!/[\r\n\x07\u200c\u0001\u0013\u0014\u0015]/.test(candidate.Text) && candidate.Text &&
            (!candidate.InlineShapes || candidate.InlineShapes.Count === 0) &&
            (!candidate.OMaths || candidate.OMaths.Count === 0) &&
            (!candidate.Fields || candidate.Fields.Count === 0)) {
          return captureContinuationFont(candidate.Font);
        }
        // Skip complete field spans, including their textual instruction codes.
        if (candidate.Fields && candidate.Fields.Count > 0) {
          var field = candidate.Fields.Item(1);
          offset = direction < 0 ? Math.min(offset - 1, field.Code.Start - 2) :
            Math.max(offset + 1, field.Result.End + 1);
        } else {
          offset += direction;
        }
      }
    }
    var style = paragraph.Style;
    if (typeof style === "string") style = doc.Styles.Item(style);
    return captureContinuationFont(style.Font);
  } catch (_) { return {}; }
}

function restoreContinuationFont(snapshot) {
  try {
    var selection = wps.Application.Selection;
    if (!selection || selection.Start !== selection.End) return;
    Object.keys(snapshot).forEach(function (property) {
      try { selection.Font[property] = snapshot[property]; } catch (_) {}
    });
    ["Position", "Subscript", "Superscript"].forEach(function (property) {
      try { selection.Font[property] = property === "Position" ? 0 : false; } catch (_) {}
    });
  } catch (_) {}
}


EqnTideModules.register("formatting", "ribbon");
