// wps-slides: host responsibilities.

function getApp() {
  try {
    if (typeof wps !== "undefined" && wps) {
      if (typeof wps.WppApplication === "function") return wps.WppApplication();
      if (wps.Application) return wps.Application;
    }
  } catch (_) {}
  return null;
}

function getPresentation() {
  var app = getApp();
  try {
    return app ? app.ActivePresentation : null;
  } catch (_) {
    return null;
  }
}

function getSelection() {
  var app = getApp();
  try {
    if (app && app.ActiveWindow && app.ActiveWindow.Selection) return app.ActiveWindow.Selection;
  } catch (_) {}
  return null;
}

function selectionType(selection) {
  try {
    return selection ? Number(selection.Type) : 0;
  } catch (_) {
    return 0;
  }
}

function isValidFontSizePt(size) {
  return typeof size === "number" && isFinite(size) && size >= 6.0 && size <= 200.0;
}

function getSlideFontSize(textRange, fallbackShape) {
  try {
    if (textRange && textRange.Font) {
      var size = Number(textRange.Font.Size);
      if (isValidFontSizePt(size)) return size;
    }
  } catch (_) {}
  try {
    if (fallbackShape && fallbackShape.TextFrame && fallbackShape.TextFrame.TextRange && fallbackShape.TextFrame.TextRange.Font) {
      var fallbackSize = Number(fallbackShape.TextFrame.TextRange.Font.Size);
      if (isValidFontSizePt(fallbackSize)) return fallbackSize;
    }
  } catch (_) {}
  return DEFAULT_SLIDE_FONT_PT;
}

function slideSize() {
  var pres = getPresentation();
  try {
    return { width: pres.PageSetup.SlideWidth, height: pres.PageSetup.SlideHeight };
  } catch (_) {
    return { width: 960, height: 540 };
  }
}

function slideCenterCoords(boxW, boxH) {
  var size = slideSize();
  return {
    left: Math.max(12, (size.width - boxW) / 2),
    top: Math.max(12, (size.height - boxH) / 2)
  };
}

function currentSlide() {
  var app = getApp();
  try {
    var view = app.ActiveWindow.View;
    if (view && view.Slide) return view.Slide;
  } catch (_) {}
  try {
    var selection = getSelection();
    if (selection && selection.SlideRange && selection.SlideRange.Count > 0) return selection.SlideRange.Item(1);
  } catch (_) {}
  return null;
}

function shapeSlide(shape) {
  try {
    if (shape && shape.Parent && shape.Parent.Shapes) return shape.Parent;
  } catch (_) {}
  return null;
}

function shapeText(shape) {
  try {
    if (shape && shape.HasTextFrame && shape.TextFrame && shape.TextFrame.HasText !== 0) {
      var text = shape.TextFrame.TextRange.Text;
      return typeof text === "string" ? text : "";
    }
  } catch (_) {}
  return "";
}

function selectedShapes(selection) {
  var shapes = [];
  try {
    var range = selection && selection.ShapeRange;
    if (range && range.Count > 0) {
      for (var i = 1; i <= range.Count; i++) shapes.push(range.Item(i));
    }
  } catch (_) {}
  return shapes;
}

/** Describe the text selection: full text frame range plus selection offsets (0-based). */
function textContext(selection) {
  var tr = null;
  try { tr = selection.TextRange; } catch (_) {}
  if (!tr) return null;
  var shape = selectedShapes(selection)[0] || null;
  if (!shape) {
    try {
      var parent = tr.Parent;
      shape = parent.TextFrame ? parent : parent.Parent;
    } catch (_) {}
  }
  var full = tr;
  var offset = 0;
  try {
    if (shape && shape.TextFrame && shape.TextFrame.TextRange) {
      full = shape.TextFrame.TextRange;
      offset = Math.max(0, Number(tr.Start) - Number(full.Start));
      if (!isFinite(offset)) offset = 0;
    }
  } catch (_) {
    full = tr;
    offset = 0;
  }
  var length = 0;
  try { length = Number(tr.Length) || 0; } catch (_) {}
  return { selection: tr, full: full, shape: shape, start: offset, length: length, slide: shape ? shapeSlide(shape) : currentSlide() };
}

function boundOf(range, shape) {
  var bounds = { left: null, top: null };
  try {
    // A collapsed cursor has zero width but a valid height; all-zero bounds mean "unknown".
    if (range && typeof range.BoundLeft === "number" && isFinite(range.BoundLeft) &&
        (range.BoundWidth > 0 || range.BoundHeight > 0)) {
      bounds.left = range.BoundLeft;
      bounds.top = range.BoundTop;
    }
  } catch (_) {}
  if (bounds.left === null && shape) {
    try {
      bounds.left = shape.Left;
      bounds.top = shape.Top;
    } catch (_) {}
  }
  if (bounds.left === null) {
    var center = slideCenterCoords(120, 36);
    bounds.left = center.left;
    bounds.top = center.top;
  }
  return bounds;
}

// ---------------------------------------------------------------------------
// Equation metadata (Tags + AlternativeText)
// ---------------------------------------------------------------------------


EqnTideModules.register("host", "bridge");
