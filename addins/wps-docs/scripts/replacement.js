// wps-docs: replacement responsibilities.

function ommlPackageToPlainText(xml, ordinalOrReplacements, latex) {
  var replacements = Array.isArray(ordinalOrReplacements)
    ? ordinalOrReplacements.slice()
    : [{ ordinal: ordinalOrReplacements, latex: latex }];
  if (replacements.length === 0) return xml;
  replacements.sort(function (a, b) { return b.ordinal - a.ordinal; });
  var nsPkg = "http://schemas.microsoft.com/office/2006/xmlPackage";
  var nsW = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
  var nsM = "http://schemas.openxmlformats.org/officeDocument/2006/math";
  var tree = new DOMParser().parseFromString(xml, "application/xml");
  if (tree.getElementsByTagName("parsererror").length) throw new Error("Invalid paragraph XML");
  var parts = tree.getElementsByTagNameNS(nsPkg, "part");
  if (!parts.length) {
    nsPkg = "http://schemas.microsoft.com/office/2006/xml/packaging";
    parts = tree.getElementsByTagNameNS(nsPkg, "part");
  }
  var documentPart = null;
  for (var i = 0; i < parts.length; i++) {
    if (parts[i].getAttributeNS(nsPkg, "name") === "/word/document.xml") documentPart = parts[i];
  }
  if (!documentPart) throw new Error("Missing paragraph document part");
  var maths = documentPart.getElementsByTagNameNS(nsM, "oMath");
  var seenOrdinals = Object.create(null);
  var deduped = [];
  for (var idx = 0; idx < replacements.length; idx++) {
    var repItem = replacements[idx];
    if (seenOrdinals[repItem.ordinal]) continue;
    seenOrdinals[repItem.ordinal] = true;
    if (!maths[repItem.ordinal]) throw new Error("Cannot locate equation in paragraph XML");
    deduped.push(repItem);
  }
  for (var k = 0; k < deduped.length; k++) {
    var rep = deduped[k];
    var math = maths[rep.ordinal];
    var run = tree.createElementNS(nsW, "w:r");
    var properties = tree.createElementNS(nsW, "w:rPr");
    for (var j = 0; j < 2; j++) {
      var property = tree.createElementNS(nsW, j === 0 ? "w:i" : "w:position");
      property.setAttributeNS(nsW, "w:val", "0");
      properties.appendChild(property);
    }
    run.appendChild(properties);
    var text = tree.createElementNS(nsW, "w:t");
    text.setAttributeNS("http://www.w3.org/XML/1998/namespace", "xml:space", "preserve");
    text.appendChild(tree.createTextNode(rep.latex));
    run.appendChild(text);
    var container = math.parentNode;
    if (container.namespaceURI === nsM && container.localName === "oMathPara" &&
        container.getElementsByTagNameNS(nsM, "oMath").length === 1) {
      container.parentNode.replaceChild(run, container);
    } else {
      container.replaceChild(run, math);
    }
  }
  return new XMLSerializer().serializeToString(tree);
}

function findToggleObjectAt(collection, start) {
  if (!collection || !collection.Count) return null;
  var lo = 1, hi = collection.Count;
  while (lo <= hi) {
    var mid = (lo + hi) >> 1;
    var candidate = null;
    var position = null;
    try {
      candidate = collection.Item(mid);
      position = candidate && candidate.Range ? candidate.Range.Start : null;
    } catch (_) {}
    if (typeof position !== "number") break;
    if (position === start) return candidate;
    if (position < start) lo = mid + 1;
    else hi = mid - 1;
  }
  for (var index = 1; index <= collection.Count; index++) {
    try {
      var item = collection.Item(index);
      if (item && item.Range && item.Range.Start === start) return item;
    } catch (_) {}
  }
  return null;
}

function findToggleEquationAt(doc, target, start, collectionName) {
  // Selection and Document can expose objects that a freshly created Range
  // does not. Use the document before the fallbacks that depend on selection.
  var owners = [target, doc, wps.Application.Selection];
  for (var i = 0; i < owners.length; i++) {
    try {
      var candidate = findToggleObjectAt(owners[i][collectionName], start);
      if (candidate && (i < 2 || !target || (candidate.Range && sameSourceStory(target, candidate.Range)))) {
        return candidate;
      }
    } catch (_) {}
  }
  return null;
}

function replaceEquationWithLatex(doc, start, end, latex, precheckedIsOmml, source) {
  doc = documentForSourceStory(doc, source);
  var target = doc.Range(start, end);
  var equation = precheckedIsOmml === false ? null : findToggleEquationAt(doc, target, start, "OMaths");
  if (equation) {
    start = equation.Range.Start;
    var paragraph = target.Paragraphs.Item(1).Range;
    var ordinal = findOmmlParagraphOrdinal(paragraph, start, doc);
    if (ordinal < 0) throw new Error("Cannot locate equation in its paragraph");
    var xml = ommlPackageToPlainText(compactFlatOpcXml(paragraph.WordOpenXML), ordinal, latex);
    // Replacing the enclosing paragraph exits WPS's equation editing context.
    // All other runs, equations, bookmarks and paragraph formatting stay in XML.
    replaceOmmlParagraphXml(doc, paragraph, xml);
  } else {
    if (precheckedIsOmml === true) {
      throw new Error("Cannot locate the native OMML container; document was not changed");
    }
    if (precheckedIsOmml !== false) {
      var nativeXml = "";
      try { nativeXml = compactFlatOpcXml(target.WordOpenXML || ""); } catch (_) {}
      if (/<(?:[A-Za-z_][\w.-]*:)?oMath(?:\s|>)/.test(nativeXml)) {
        throw new Error("Cannot locate the native OMML container; document was not changed");
      }
    }
    try {
      if (target.InlineShapes && target.InlineShapes.Count === 1) {
        var shpRange = target.InlineShapes.Item(1).Range;
        if (shpRange && typeof shpRange.Start === "number" && typeof shpRange.End === "number") {
          var shpStart = shpRange.Start;
          var shpEnd = trimTrailingBreaks(doc, shpStart, shpRange.End);
          if (shpStart === start && shpEnd > end) {
            start = shpStart;
            target = doc.Range(shpStart, shpEnd);
          }
        }
      }
    } catch (_) {}
    withWriterMutation(doc, target, function () {
      target.Text = latex;
      return doc.Range(start, start + latex.length).Text === latex;
    });
  }
  try {
    var inserted = doc.Range(start, start + latex.length);
    if (inserted.Font) {
      inserted.Font.Position = 0;
      inserted.Font.Subscript = false;
      inserted.Font.Superscript = false;
    }
  } catch (formatError) { wpsLog("Optional LaTeX formatting failed: " + formatError); }
  return start + latex.length;
}

/**
 * Batch convert multiple equations in a highlighted range to LaTeX $...$ strings in-place.
 */
function readToggleEquationXml(doc, item, refreshAnchor) {
  doc = documentForSourceStory(doc, item.sourceRange || (item.sourceObject && item.sourceObject.Range));
  // The marker-sized replacement range can omit the OLE embedding.
  var sourceEnd = typeof item.sourceEnd === "number" ? item.sourceEnd : item.end;
  if (refreshAnchor) {
    item.validationRange = duplicateSourceRange(doc.Range(item.start, sourceEnd));
  }
  var anchorValid = false;
  try {
    if (!item.validationRange) item.validationRange = duplicateSourceRange(item.sourceRange || doc.Range(item.start, sourceEnd));
    anchorValid = !!item.validationRange && item.validationRange.Start === item.start && item.validationRange.End === sourceEnd;
  } catch (_) {}
  if (!anchorValid) {
    throw new Error("Source conflict: the original equation anchor changed at " + item.start + ".");
  }
  var source;
  var xml;
  try {
    source = item.sourceObject ? item.sourceObject.Range : item.sourceRange;
    if (source && source.Start === item.start && source.End === sourceEnd) xml = source.WordOpenXML;
  } catch (_) {}
  if (!xml) {
    var fallbackRange = doc.Range(item.start, sourceEnd);
    source = fallbackRange;
    if (item.sourceObject) {
      var collection = item.isOmml ? "OMaths" : "InlineShapes";
      var liveObject = findToggleEquationAt(doc, fallbackRange, item.start, collection);
      if (!liveObject) throw new Error("The equation range changed at " + item.start + ".");
      source = liveObject.Range;
      item.sourceObject = liveObject;
      if (source && typeof source.End === "number" && source.End >= sourceEnd) {
        item.sourceEnd = source.End;
      }
    }
    try { xml = source && source.WordOpenXML; } catch (_) {}
    if (!xml && fallbackRange && source !== fallbackRange) {
      try { xml = fallbackRange.WordOpenXML; } catch (_) {}
    }
    if (!xml && item.sourceObject) {
      throw new Error("WPS returned empty equation XML at " + item.start + ".");
    }
  }
  return compactFlatOpcXml(xml || "");
}

function findOmmlParagraphOrdinal(paragraph, eqStart, doc) {
  // A selection collection may omit unselected equations earlier in this paragraph.
  var maths = findOmmlTargetsInRange(paragraph, doc, false);
  for (var index = 0; index < maths.length; index++) {
    if (maths[index].start === eqStart) return index;
  }
  return -1;
}

function getOmmlParagraphInfo(doc, item) {
  if (!doc || !item || item.isOmml === false) return null;
  try {
    var target = doc.Range(item.start, item.end);
    var equation = findToggleEquationAt(doc, target, item.start, "OMaths");
    if (!equation || !equation.Range) return null;
    var eqStart = equation.Range.Start;
    if (!target.Paragraphs || typeof target.Paragraphs.Item !== "function") return null;
    var paraItem = target.Paragraphs.Item(1);
    var paragraph = paraItem && paraItem.Range ? paraItem.Range : null;
    if (!paragraph || typeof paragraph.Start !== "number" || typeof paragraph.End !== "number" ||
        typeof paragraph.WordOpenXML !== "string") {
      return null;
    }
    var ordinal = findOmmlParagraphOrdinal(paragraph, eqStart, doc);
    if (ordinal < 0) return null;
    return {
      paragraph: paragraph,
      paraStart: paragraph.Start,
      paraEnd: paragraph.End,
      ordinal: ordinal,
      eqStart: eqStart
    };
  } catch (_) {
    return null;
  }
}

function trimTrailingTableMarkers(doc, paraStart, paraEnd) {
  var pEnd = paraEnd;
  while (pEnd > paraStart) {
    try {
      if (doc.Range(pEnd - 1, pEnd).Text !== "\u0007") break;
      pEnd--;
    } catch (_) { break; }
  }
  return pEnd;
}

function replaceOmmlParagraphXml(doc, paragraph, rewrittenXml) {
  var pEnd = trimTrailingTableMarkers(doc, paragraph.Start, paragraph.End);
  var origDocEnd = getDocEnd(doc);
  var hadTrailingCr = false;
  if (pEnd > paragraph.Start) {
    try {
      hadTrailingCr = doc.Range(pEnd - 1, pEnd).Text === "\r";
    } catch (_) {}
  }
  var excludeFinalBreak = hadTrailingCr && paragraph.Start > 0 && pEnd === origDocEnd && pEnd > paragraph.Start + 1;
  var targetEnd = excludeFinalBreak ? pEnd - 1 : pEnd;
  var paragraphTarget = doc.Range(paragraph.Start, targetEnd);
  withWriterMutation(doc, paragraphTarget, function (transaction) {
    paragraphTarget.InsertXML(rewrittenXml);
    var curEnd = getDocEnd(doc);
    var newTargetEnd = targetEnd + (curEnd - origDocEnd);
    if (excludeFinalBreak) {
      if (newTargetEnd > paragraph.Start && newTargetEnd <= curEnd) {
        try {
          if (doc.Range(newTargetEnd - 1, newTargetEnd).Text === "\r") {
            doc.Range(newTargetEnd - 1, newTargetEnd).Delete();
          }
        } catch (_) {}
      }
    } else if (hadTrailingCr && pEnd < origDocEnd && newTargetEnd > paragraph.Start && newTargetEnd <= curEnd) {
      try {
        var tailChar = doc.Range(newTargetEnd - 1, newTargetEnd).Text;
        if (tailChar !== "\r" && tailChar !== "\n") {
          doc.Range(newTargetEnd, newTargetEnd).Text = "\r";
        }
      } catch (_) {}
    }
    return curEnd !== origDocEnd || !transaction.sourceIntact();
  });
}


EqnTideModules.register("replacement", "latex_to_equation");
