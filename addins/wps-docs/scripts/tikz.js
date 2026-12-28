// Capture and replace inline TikZ pictures within their original Writer story.

function selectedWriterTikzPicture(selection) {
  var range = selection && (selection.Range || selection);
  if (!range) return null;
  var shapes = null;
  try { shapes = selection.InlineShapes; } catch (_) {}
  try {
    if (!shapes || !shapes.Count) shapes = range.InlineShapes;
    if (!shapes || Number(shapes.Count) !== 1) return null;
    var picture = shapes.Item(1);
    if (!readTikzTag(picture) || !picture.Range || !sameSourceStory(range, picture.Range)) return null;
    var start = picture.Range.Start;
    if (range.Start === range.End) return range.Start >= start && range.Start <= start + 1 ? picture : null;
    return range.Start === start && (range.End === start + 1 || range.End === picture.Range.End) ? picture : null;
  } catch (_) { return null; }
}

function writerTikzPictures(range, doc) {
  var pictures = [];
  if (range.End <= range.Start) return pictures;
  visitRangeEquations(range, doc, "InlineShapes", function (picture) {
    if (!readTikzTag(picture)) return false;
    pictures.push(picture);
    return true;
  }, false);
  return pictures;
}

function writerTikzPictureAt(doc, position) {
  var range = doc.Range(position, position + 1);
  var found = findInsertedInlineShape(doc, range, position);
  return found && found.start === position && sameSourceStory(range, found.range) ? found.shape : null;
}

function captureWriterTikzPicture(picture, document) {
  var pictureRange = picture.Range;
  var doc = documentForSourceStory(document, pictureRange);
  var range = doc.Range(pictureRange.Start, pictureRange.Start + 1);
  if (!sameSourceStory(range, pictureRange)) throw new Error("Source conflict: the TikZ image belongs to another story.");
  var xml = "";
  try { xml = pictureRange.WordOpenXML || ""; } catch (_) {}
  var tag = readTikzTag(picture);
  return { doc: doc, snapshot: captureWriterSource(range, document),
    data: xml || tag, format: xml ? "flat_opc" : "tikz_tag", tag: tag };
}

function insertWriterTikzImage(doc, range, image) {
  var shapes = range.InlineShapes;
  if (!shapes || typeof shapes.AddPicture !== "function") shapes = sourceDocument(doc).InlineShapes;
  var picture = shapes.AddPicture(image.path, false, true, range);
  if (!picture || !picture.Range || !sameSourceStory(range, picture.Range)) {
    throw new Error("The host did not create an inline TikZ picture in the source story.");
  }
  picture.LockAspectRatio = 0;
  picture.Width = image.width;
  picture.Height = image.height;
  picture.LockAspectRatio = -1;
  picture.AlternativeText = image.tag;
  var font = picture.Range.Font;
  font.Subscript = false;
  font.Superscript = false;
  font.Position = 0;
  if (readTikzTag(picture) !== image.tag || !isFinite(picture.Width) || picture.Width <= 0 ||
      !isFinite(picture.Height) || picture.Height <= 0 ||
      Math.abs(picture.Width - image.width) > 0.5 || Math.abs(picture.Height - image.height) > 0.5 ||
      Number(font.Position) !== 0) throw new Error("The host could not verify the inline TikZ picture.");
}

function replaceWriterTikzText(doc, range, image) {
  return withWriterMutation(doc, range, function (snapshot) {
    if (snapshot.end > snapshot.start) range.Delete();
    var point = doc.Range(snapshot.start, snapshot.start);
    insertWriterTikzImage(doc, point, image);
    if (getDocEnd(doc) !== snapshot.documentEnd - (snapshot.end - snapshot.start) + 1 ||
        readTikzTag(writerTikzPictureAt(doc, snapshot.start)) !== image.tag) {
      throw new Error("The inline TikZ picture was not inserted at the captured position.");
    }
    return snapshot.start + 1;
  });
}

function replaceWriterTikzPicture(source, insert, verify, length) {
  var doc = source.doc;
  var range = validateWriterSource(source.snapshot, sourceDocument(doc));
  var start = range.Start;
  var end = range.End;
  if (end !== start + 1 || readTikzTag(writerTikzPictureAt(doc, start)) !== source.tag) {
    throw new Error("Source conflict: the original TikZ image changed.");
  }
  // Stage beside the source so an image without a Flat OPC export remains recoverable.
  var point = doc.Range(end, end);
  return withWriterMutation(doc, point, function (snapshot) {
    insert(point);
    if (getDocEnd(doc) !== snapshot.documentEnd + length || !verify(end) ||
        readTikzTag(writerTikzPictureAt(doc, start)) !== source.tag) {
      throw new Error("The replacement could not be verified beside the original TikZ image.");
    }
    var deletionError = null;
    try { doc.Range(start, end).Delete(); } catch (error) { deletionError = error; }
    if (getDocEnd(doc) === snapshot.documentEnd + length - 1 && verify(start)) return start + length;
    if (getDocEnd(doc) === snapshot.documentEnd + length && verify(end) &&
        readTikzTag(writerTikzPictureAt(doc, start)) === source.tag) {
      throw deletionError || new Error("The original TikZ image could not be removed.");
    }
    snapshot.start = start;
    snapshot.text = source.snapshot.text;
    snapshot.xml = source.format === "flat_opc" ? source.data : "";
    var failure = new Error("Recovery required at " + start + ": the original TikZ image's removal could not be verified.");
    failure.eqntideRecoveryRequired = true;
    throw failure;
  });
}

function InsertTikz(captured) {
  var action = beginOfficeAction("insert", captured);
  if (!action) return;
  action.kind = "tikz";
  try {
    if (!action.sourceSnapshot) captureWriterActionTarget(action, "insert");
    startTikzSession(action, { data: "", format: "tikz" }, function (image) {
      var range = validateWriterSource(action.sourceSnapshot, action.document);
      var doc = documentForSourceStory(action.document, range);
      action.range = range;
      action.font = action.clickFont;
      action.committedEnd = replaceWriterTikzText(doc, range, image);
      moveCursorAfterRange(doc, action.committedEnd);
      restoreActionContinuation(action);
    });
  } catch (error) {
    failOfficeAction(action, error.message || String(error));
  }
}

function captureWriterTikzEdit(action, selection) {
  var picture = selectedWriterTikzPicture(selection);
  if (!picture) return false;
  action.kind = "tikz";
  action.tikzSource = captureWriterTikzPicture(picture, action.document);
  return true;
}

function EditTikz(captured) {
  var action = beginOfficeAction("edit", captured);
  if (!action) return;
  action.kind = "tikz";
  try {
    if (!captured) captureWriterTikzEdit(action, wps.Application.Selection);
    if (!action.tikzSource) {
      rejectTikzEditSelection(action);
      return;
    }
    editWriterTikz(action);
  } catch (error) {
    failOfficeAction(action, error.message || String(error));
  }
}

function editWriterTikz(action) {
  var source = action.tikzSource;
  startTikzSession(action, source, function (image) {
    var end = replaceWriterTikzPicture(source, function (point) {
      insertWriterTikzImage(source.doc, point, image);
    }, function (position) {
      return readTikzTag(writerTikzPictureAt(source.doc, position)) === image.tag;
    }, 1);
    moveCursorAfterRange(source.doc, end);
  });
}

function writerTikzTextBoundary(doc, start, end, text, offset) {
  var guess = start + offset;
  var prefix = text.slice(0, offset);
  if (guess <= end && doc.Range(start, guess).Text === prefix) return guess;
  var low = start;
  var high = end;
  while (low <= high) {
    var middle = Math.floor((low + high) / 2);
    var actual = doc.Range(start, middle).Text;
    if (actual === prefix) return middle;
    if (actual.length < offset) low = middle + 1;
    else high = middle - 1;
  }
  throw new Error("Source conflict: the TikZ block's UTF-16 offsets could not be mapped to the document.");
}

function captureWriterTikzScan(doc, range, caret) {
  var text = range.Text;
  if (typeof text !== "string" || !/\\begin\s*\{tikzpicture\}/.test(text)) return null;
  var start = range.Start;
  var end = range.End;
  var scope = captureWriterSource(range, doc);
  return { text: text, caret: caret, prepare: function (matches) {
    validateWriterSource(scope, doc);
    return matches.map(function (match) {
      var from = writerTikzTextBoundary(doc, start, end, text, match.utf16_start);
      var to = writerTikzTextBoundary(doc, start, end, text, match.utf16_end);
      var target = doc.Range(from, to);
      if (target.Text !== match.raw) throw new Error("Source conflict: the original TikZ text changed.");
      var snapshot = captureWriterSource(target, doc);
      return { code: match.code, apply: function (image) {
        var current = validateWriterSource(snapshot, doc);
        if (current.Start !== from || current.End !== to ||
            doc.Range(start, to).Text !== text.slice(0, match.utf16_end)) {
          throw new Error("Source conflict: the original TikZ text moved.");
        }
        if (/[\u0001\u0002\u0007\u0013-\u0015\ufffc]/.test(current.Text) ||
            (current.InlineShapes && current.InlineShapes.Count) || (current.OMaths && current.OMaths.Count) ||
            (current.Fields && current.Fields.Count)) {
          throw new Error("The TikZ text overlaps a document object.");
        }
        replaceWriterTikzText(doc, current, image);
      } };
    });
  } };
}

function captureWriterTikzToggle(action, selection) {
  var range = duplicateSourceRange(selection);
  var doc = documentForSourceStory(action.document, range);
  var pictures = writerTikzPictures(range, doc);
  var selected = selectedWriterTikzPicture(selection);
  if (!pictures.length && selected) pictures.push(selected);
  if (pictures.length) {
    pictures.sort(function (left, right) { return right.Range.Start - left.Range.Start; });
    action.tikzSelection = { pictures: pictures.map(function (picture) {
      var source = captureWriterTikzPicture(picture, action.document);
      source.apply = function (code) {
        var text = code.replace(/\r\n|\n/g, "\r");
        replaceWriterTikzPicture(source, function (point) { point.Text = text; }, function (position) {
          return doc.Range(position, position + text.length).Text === text;
        }, text.length);
      };
      return source;
    }), scans: [] };
    return;
  }
  var caret = null;
  if (range.Start === range.End) {
    var para = range.Paragraphs || selection.Paragraphs;
    if (para && para.Count) {
      var paragraph = duplicateSourceRange(para.Item(1).Range);
      if (!sameSourceStory(range, paragraph)) throw new Error("Source conflict: the selected paragraph belongs to another story.");
      caret = doc.Range(paragraph.Start, range.Start).Text.length;
      range = paragraph;
    }
  }
  var scan = captureWriterTikzScan(doc, range, caret);
  action.tikzSelection = { pictures: [], scans: scan ? [scan] : [] };
}

function ToggleTikz(captured) {
  var action = beginOfficeAction("toggle_tikz", captured);
  if (!action) return;
  try {
    if (!action.tikzSelection) captureWriterTikzToggle(action, wps.Application.Selection);
    runTikzToggle(action, action.tikzSelection.pictures, action.tikzSelection.scans);
  } catch (error) {
    failOfficeAction(action, error.message || String(error));
  }
}

EqnTideModules.register("tikz", "toggle");
