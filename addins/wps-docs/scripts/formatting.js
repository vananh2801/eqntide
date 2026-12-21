// wps-docs: formatting responsibilities.

function writerParagraphFormat(range) {
  var values = {};
  ["Alignment", "LeftIndent", "RightIndent", "CharacterUnitFirstLineIndent", "FirstLineIndent"].forEach(function (name) {
    try {
      var value = range.ParagraphFormat[name];
      if (typeof value === "number" && isFinite(value) && value !== 9999999) values[name] = value;
    } catch (_) {}
  });
  return values;
}

function applyWriterParagraphFormat(range, values) {
  ["Alignment", "LeftIndent", "RightIndent", "CharacterUnitFirstLineIndent", "FirstLineIndent"].forEach(function (name) {
    if (!Object.prototype.hasOwnProperty.call(values, name)) return;
    try { range.ParagraphFormat[name] = values[name]; } catch (_) {}
  });
}

function centerWriterParagraph(range) {
  applyWriterParagraphFormat(range, { Alignment: 1, CharacterUnitFirstLineIndent: 0, FirstLineIndent: 0 });
}

function writerRangeHasContent(range) {
  if (range.Start === range.End) return false;
  if (/[^ \t\u00a0\u200c\r\n\u0007]/.test(range.Text || "")) return true;
  var names = ["InlineShapes", "OMaths", "Fields"];
  for (var index = 0; index < names.length; index++) {
    try { if (range[names[index]] && range[names[index]].Count > 0) return true; } catch (_) {}
  }
  return false;
}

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


// WPS can expose a zero-sized OLE object as w:pict without an InlineShape.
// Inspect only the inserted range and only a single equation's VML shape.
function writerEquationXmlSize(range) {
  var xml;
  try { xml = range.WordOpenXML; } catch (_) { return null; }
  if (!xml || typeof xml !== "string") return null;
  var objects = xml.match(/<o:OLEObject\b[^>]*>/gi);
  var shapes = xml.match(/<v:shape\b[^>]*>/gi);
  if (!objects || objects.length !== 1 || !/\bProgID=["']Equation\./i.test(objects[0]) ||
      !shapes || shapes.length !== 1) return null;
  var shapeId = /\bShapeID=["']([^"']+)["']/i.exec(objects[0]);
  var id = /\sid=["']([^"']+)["']/i.exec(shapes[0]);
  if (shapeId && (!id || shapeId[1] !== id[1])) return null;
  var style = /\bstyle=["']([^"']+)["']/i.exec(shapes[0]);
  if (!style) return null;
  var width = /(?:^|;)\s*width\s*:\s*([\d.]+)\s*pt\s*(?:;|$)/i.exec(style[1]);
  var height = /(?:^|;)\s*height\s*:\s*([\d.]+)\s*pt\s*(?:;|$)/i.exec(style[1]);
  if ((width && Number(width[1]) === 0) || (height && Number(height[1]) === 0)) return false;
  return width && height && Number(width[1]) > 0 && Number(height[1]) > 0 ? true : null;
}

function writerShapeSize(shape) {
  if (!shape) return null;
  var width, height;
  try { width = shape.Width; } catch (_) {}
  try { height = shape.Height; } catch (_) {}
  if (typeof width === "string" && width.trim()) width = Number(width);
  if (typeof height === "string" && height.trim()) height = Number(height);
  if (width === 0 || height === 0) return false;
  return width > 0 && height > 0 && width < 9999999 && height < 9999999 ? true : null;
}

function writerHasEquationDimensions(data) {
  return typeof data.width_pt === "number" && isFinite(data.width_pt) && data.width_pt > 0 &&
    typeof data.height_pt === "number" && isFinite(data.height_pt) && data.height_pt > 0;
}

// Unlock a collapsed aspect ratio only for the duration of the repair.
function restoreWriterEquationSize(shape, data) {
  var lock;
  try { lock = shape.LockAspectRatio; } catch (_) {}
  try {
    if (lock) {
      try { shape.LockAspectRatio = 0; } catch (_) {}
    }
    try { shape.Width = data.width_pt; } catch (_) {}
    try { shape.Height = data.height_pt; } catch (_) {}
  } finally {
    if (lock) {
      try { shape.LockAspectRatio = lock; } catch (_) {}
    }
  }
}

// Use whole points only on retry, keeping the original OLE and EMF payloads.
function writerWholePointPackage(xml, data) {
  if (!writerHasEquationDimensions(data)) return null;
  var width = Math.max(1, Math.round(data.width_pt));
  var height = Math.max(1, Math.round(data.height_pt));
  var style = /(<v:shape\b[^>]*\bstyle=")width:[\d.]+pt;height:[\d.]+pt(?=;|")/i;
  if (!style.test(xml)) return null;
  return xml.replace(style, '$1width:' + width + 'pt;height:' + height + 'pt')
    .replace(/w:dxaOrig="\d+" w:dyaOrig="\d+"/, 'w:dxaOrig="' + width * 20 + '" w:dyaOrig="' + height * 20 + '"');
}

EqnTideModules.register("formatting", "ribbon");
