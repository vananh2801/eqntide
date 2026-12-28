// Capture and replace TikZ pictures within their original Writer story.

var WRITER_TIKZ_SOURCE_BOX = "EqnTideTikZSource";

function isWriterTikzPicture(shape) {
  return (shape.Type === 13 || shape.Type === 11) && !!readTikzTag(shape);
}

function isWriterTikzBox(shape) {
  return shape.Type === 17 && shape.AlternativeText === WRITER_TIKZ_SOURCE_BOX;
}

function selectedWriterTikzPicture(selection) {
  if (selection && selection.Type === 8) {
    var floating = selection.ShapeRange;
    if (!floating || floating.Count !== 1) return null;
    var shape = floating.Item(1);
    return isWriterTikzPicture(shape) ? shape : null;
  }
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

function writerTikzInsertWidth(action) {
  // Use section margins even when the insertion point is inside a table.
  var setup;
  try { setup = action.clickRange.Sections.Item(1).PageSetup; } catch (_) {}
  try {
    setup = setup || action.clickRange.PageSetup || action.document.PageSetup;
    return (setup.PageWidth - setup.LeftMargin - setup.RightMargin) / 3;
  } catch (_) { return null; }
}

function InsertTikz(captured) {
  var action = beginOfficeAction("insert", captured);
  if (!action) return;
  action.kind = "tikz";
  try {
    if (!action.sourceSnapshot) captureWriterActionTarget(action, "insert");
    startTikzSession(action, { data: "", format: "tikz", width: writerTikzInsertWidth(action) }, function (image) {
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
  action.tikzSource = selection.Type === 8
    ? captureFloatingTikz(action.document, picture)
    : captureWriterTikzPicture(picture, action.document);
  action.tikzSource.width = picture.Width;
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
    if (source.floating) {
      replaceFloatingTikz(source, image);
      return;
    }
    var end = replaceWriterTikzPicture(source, function (point) {
      insertWriterTikzImage(source.doc, point, image);
    }, function (position) {
      return readTikzTag(writerTikzPictureAt(source.doc, position)) === image.tag;
    }, 1);
    moveCursorAfterRange(source.doc, end);
  });
}

// Floating shapes share a paragraph anchor. Only the selected shape owns its tag.
function writerTikzBoxText(shape) {
  var body = shape.TextFrame.TextRange;
  if ((body.InlineShapes && body.InlineShapes.Count) || (body.OMaths && body.OMaths.Count) ||
      (body.Fields && body.Fields.Count) || (body.Tables && body.Tables.Count)) {
    throw new Error("The TikZ source box contains other objects.");
  }
  return body.Text.replace(/\r$/, "");
}

function captureFloatingTikz(doc, shape) {
  var box = isWriterTikzBox(shape);
  var tag = box ? WRITER_TIKZ_SOURCE_BOX : readTikzTag(shape);
  var anchor = duplicateSourceRange(shape.Anchor);
  if (!tag || !anchor || !shape.ID || !sameSourceStory(anchor, doc.Content)) {
    throw new Error("Source conflict: the floating TikZ anchor is unavailable.");
  }
  return { doc: doc, floating: shape, id: shape.ID, anchor: anchor, tag: tag,
    text: box ? writerTikzBoxText(shape) : null, data: tag, format: "tikz_tag" };
}

function validateFloatingTikz(source) {
  var shape = source.floating;
  var matches = false;
  try {
    matches = shape.ID === source.id && sameSourceStory(shape.Anchor, source.anchor) &&
      shape.Anchor.Paragraphs.Item(1).Range.Start === source.anchor.Paragraphs.Item(1).Range.Start &&
      (source.text === null ? isWriterTikzPicture(shape) && readTikzTag(shape) === source.tag
        : isWriterTikzBox(shape) && writerTikzBoxText(shape) === source.text);
  } catch (_) {}
  if (!matches) throw new Error("Source conflict: the floating TikZ object changed or became unavailable.");
}

function copyFloatingTikzLayout(shape, staged) {
  if (shape.Rotation) staged.Rotation = shape.Rotation;
  staged.LayoutInCell = shape.LayoutInCell;
  var wrap = shape.WrapFormat;
  var target = staged.WrapFormat;
  ["Type", "Side", "DistanceLeft", "DistanceRight", "DistanceTop", "DistanceBottom", "AllowOverlap"].forEach(function (name) {
    target[name] = wrap[name];
  });
  staged.RelativeHorizontalPosition = shape.RelativeHorizontalPosition;
  staged.RelativeVerticalPosition = shape.RelativeVerticalPosition;
  staged.Left = shape.Left;
  staged.Top = shape.Top;
  staged.LockAnchor = shape.LockAnchor;
  while (staged.ZOrderPosition > shape.ZOrderPosition + 1) {
    var previous = staged.ZOrderPosition;
    staged.ZOrder(3); // msoSendBackward
    if (staged.ZOrderPosition >= previous) break;
  }
  // Writer can renumber adjacent anchors when it inserts a shape at the paragraph start.
  if (!sameSourceStory(staged.Anchor, shape.Anchor) ||
      staged.Anchor.Paragraphs.Item(1).Range.Start !== shape.Anchor.Paragraphs.Item(1).Range.Start ||
      target.Type !== wrap.Type || target.Side !== wrap.Side ||
      staged.RelativeHorizontalPosition !== shape.RelativeHorizontalPosition ||
      staged.RelativeVerticalPosition !== shape.RelativeVerticalPosition ||
      Math.abs(staged.Left - shape.Left) > 0.5 || Math.abs(staged.Top - shape.Top) > 0.5) {
    throw new Error("WPS could not preserve the floating TikZ layout.");
  }
}

function fillWriterTikzBox(box, code) {
  box.AlternativeText = WRITER_TIKZ_SOURCE_BOX;
  box.Line.Visible = 0;
  var frame = box.TextFrame;
  var body = frame.TextRange;
  body.Text = code;
  body.Font.Name = "Consolas";
  body.Font.Size = 10;
  body.ParagraphFormat.Alignment = 0;
  body.ParagraphFormat.SpaceAfter = 0;
  frame.AutoSize = -1;
  if (!isWriterTikzBox(box) || writerTikzBoxText(box) !== code) {
    throw new Error("WPS could not verify the floating TikZ source.");
  }
}

function replaceFloatingTikz(source, image, code) {
  validateFloatingTikz(source);
  var shape = source.floating;
  var shapes = source.doc.Shapes;
  var anchor = shape.Anchor.Duplicate;
  anchor.SetRange(anchor.Start, anchor.Start);
  var staged = null;
  var removing = false;
  try {
    if (image) {
      staged = shapes.AddPicture(image.path, false, true, 0, 0, image.width, image.height, anchor);
      staged.AlternativeText = image.tag;
      if (!isWriterTikzPicture(staged) || readTikzTag(staged) !== image.tag ||
          !isFinite(staged.Width) || !isFinite(staged.Height) ||
          Math.abs(staged.Width - image.width) > 0.5 || Math.abs(staged.Height - image.height) > 0.5) {
        throw new Error("WPS could not verify the floating TikZ picture.");
      }
    } else {
      staged = shapes.AddTextbox(1, 0, 0, Math.max(156, shape.Width), shape.Height, anchor);
      fillWriterTikzBox(staged, code.trim().replace(/\r\n|\n/g, "\r"));
    }
    copyFloatingTikzLayout(shape, staged);
    removing = true;
    var count = shapes.Count;
    shape.Delete();
    if (shapes.Count !== count - 1) throw new Error("WPS did not remove the original TikZ object.");
  } catch (error) {
    if (staged) {
      try {
        // Some hosts report a failure after deleting the source. Keep the verified result in that case.
        if (removing) {
          var originalPresent = false;
          for (var index = 1; index <= shapes.Count; index++) {
            if (shapes.Item(index).ID === source.id) originalPresent = true;
          }
          if (!originalPresent) throw error;
        }
        staged.Delete();
      } catch (_) {
        var failure = new Error("Recovery required: check the floating TikZ object and its replacement.");
        failure.eqntideRecoveryRequired = true;
        throw failure;
      }
    }
    throw error;
  }
  try { staged.Select(); } catch (_) {}
}

function floatingTikzScan(source) {
  var text = source.text.trim().replace(/\r\n?|\v/g, "\n");
  return { text: text, caret: null, prepare: function (matches) {
    if (matches.length !== 1 || matches[0].raw !== text) {
      throw new Error("The TikZ source box must contain one complete diagram and no other text.");
    }
    return [{ code: matches[0].code, apply: function (image) { replaceFloatingTikz(source, image); } }];
  } };
}

function captureFloatingTikzToggle(action, selection) {
  var doc = action.document;
  var pictures = [];
  var boxes = [];
  var selected = selection.Type === 8;
  var range = selection.Range || selection;
  if (!selected && range.StoryType !== 5) return false;
  var shapes = selected ? selection.ShapeRange : doc.Shapes;
  for (var index = 1; index <= shapes.Count; index++) {
    var shape = shapes.Item(index);
    if (selected && isWriterTikzPicture(shape)) {
      pictures.push(captureFloatingTikz(doc, shape));
    } else if (isWriterTikzBox(shape) && (selected || sameSourceStory(range, shape.TextFrame.TextRange))) {
      boxes.push(shape);
    }
  }
  if (!selected && !boxes.length) return false;
  if (!selected && boxes.length > 1) throw new Error("Select a single TikZ source box.");
  pictures.forEach(function (source) {
    source.apply = function (code) { replaceFloatingTikz(source, null, code); };
  });
  action.tikzSelection = { pictures: pictures, scans: pictures.length ? [] : boxes.map(function (box) {
    return floatingTikzScan(captureFloatingTikz(doc, box));
  }) };
  return true;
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
  // A caret can be inside a multiline block. Avoid exporting the entire story as Flat OPC.
  var scope = caret === null ? captureWriterSource(range, doc) : null;
  return { text: text, caret: caret, prepare: function (matches) {
    if (scope) {
      validateWriterSource(scope, doc);
    } else {
      if (!sameSourceStory(range, doc.Content) || range.Start !== start || range.End !== end || range.Text !== text) {
        throw new Error("Source conflict: the TikZ text changed during analysis.");
      }
      matches = matches.filter(function (match) {
        return match.utf16_start <= caret && caret <= match.utf16_end;
      }).slice(-1);
    }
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
  if (captureFloatingTikzToggle(action, selection)) return;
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
    var story = duplicateSourceRange(doc.Content);
    if (!sameSourceStory(range, story)) throw new Error("Source conflict: the selected story is unavailable.");
    caret = doc.Range(story.Start, range.Start).Text.length;
    range = story;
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
