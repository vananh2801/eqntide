// wps-docs: replacement responsibilities.

function isSupportedMcChoice(choice) {
  var requires = choice.getAttribute("Requires");
  if (!requires) return true;
  var tokens = requires.trim().split(/\s+/);
  for (var idx = 0; idx < tokens.length; idx++) {
    if (tokens[idx].toLowerCase() === "mtype") return false;
  }
  return true;
}

function selectMcAlternateContentBranch(altNode, nsMc) {
  var fallback = null;
  for (var idx = 0; idx < altNode.childNodes.length; idx++) {
    var child = altNode.childNodes[idx];
    if (!child || child.nodeType !== 1) continue;
    var isMc = child.namespaceURI === nsMc || !child.namespaceURI;
    if (isMc && child.localName === "Choice" && isSupportedMcChoice(child)) {
      return child;
    }
    if (!fallback && isMc && child.localName === "Fallback") {
      fallback = child;
    }
  }
  return fallback;
}

function collectVisibleParagraphOmaths(root, nsM, nsMc) {
  var out = [];
  function walk(node) {
    if (!node || !node.childNodes) return;
    for (var idx = 0; idx < node.childNodes.length; idx++) {
      var child = node.childNodes[idx];
      if (!child || child.nodeType !== 1) continue;
      if ((child.namespaceURI === nsMc || !child.namespaceURI) && child.localName === "AlternateContent") {
        var branch = selectMcAlternateContentBranch(child, nsMc);
        if (branch) walk(branch);
        continue;
      }
      if ((child.namespaceURI === nsM || !child.namespaceURI) && child.localName === "oMath") {
        out.push(child);
        continue;
      }
      walk(child);
    }
  }
  walk(root);
  return out;
}

function replaceOmathInOmathPara(container, math, run, nsM) {
  var directOmaths = [];
  for (var idx = 0; idx < container.childNodes.length; idx++) {
    var child = container.childNodes[idx];
    if (child && child.nodeType === 1 && (child.namespaceURI === nsM || !child.namespaceURI) && child.localName === "oMath") {
      directOmaths.push(child);
    }
  }
  if (directOmaths.length <= 1) {
    container.parentNode.replaceChild(run, container);
    return;
  }
  if (math === directOmaths[0]) {
    container.removeChild(math);
    container.parentNode.insertBefore(run, container);
    return;
  }
  if (math === directOmaths[directOmaths.length - 1]) {
    var afterContainer = container.nextSibling;
    container.removeChild(math);
    container.parentNode.insertBefore(run, afterContainer);
    return;
  }
  var tailPara = container.cloneNode(false);
  var prNode = null;
  var afterMath = [];
  var seenMath = false;
  for (var cIdx = 0; cIdx < container.childNodes.length; cIdx++) {
    var node = container.childNodes[cIdx];
    if (node === math) {
      seenMath = true;
      continue;
    }
    if (!seenMath && node.nodeType === 1 && (node.namespaceURI === nsM || !node.namespaceURI) && node.localName === "oMathParaPr") {
      prNode = node;
    }
    if (seenMath) {
      afterMath.push(node);
    }
  }
  if (prNode) {
    tailPara.appendChild(prNode.cloneNode(true));
  }
  for (var aIdx = 0; aIdx < afterMath.length; aIdx++) {
    tailPara.appendChild(container.removeChild(afterMath[aIdx]));
  }
  container.removeChild(math);
  var insertAnchor = container.nextSibling;
  container.parentNode.insertBefore(run, insertAnchor);
  container.parentNode.insertBefore(tailPara, insertAnchor);
}

function centerWriterXmlParagraph(tree, paragraph, nsW) {
  var properties = null;
  for (var index = 0; index < paragraph.childNodes.length; index++) {
    var child = paragraph.childNodes[index];
    if (child.nodeType === 1 && child.namespaceURI === nsW && child.localName === "pPr") properties = child;
  }
  if (!properties) {
    properties = tree.createElementNS(nsW, "w:pPr");
    paragraph.insertBefore(properties, paragraph.firstChild);
  }
  var alignments = properties.getElementsByTagNameNS(nsW, "jc");
  var alignment = alignments.length ? alignments[0] : tree.createElementNS(nsW, "w:jc");
  alignment.setAttributeNS(nsW, "w:val", "center");
  if (!alignments.length) properties.appendChild(alignment);
  var indents = properties.getElementsByTagNameNS(nsW, "ind");
  for (var indentIndex = 0; indentIndex < indents.length; indentIndex++) {
    var indent = indents[indentIndex];
    if (indent.hasAttributeNS(nsW, "firstLine") || indent.hasAttributeNS(nsW, "firstLineChars")) {
      indent.setAttributeNS(nsW, "w:firstLine", "0");
      indent.setAttributeNS(nsW, "w:firstLineChars", "0");
    }
  }
}

function writerXmlEquationIsStandalone(paragraph, equation, nsW, nsMc) {
  function hasContent(node) {
    if (node === equation) return false;
    if (node.nodeType === 3) return /[^ \t\u00a0\u200c\r\n\u0007]/.test(node.nodeValue || "");
    if (node.nodeType !== 1) return false;
    if ((node.namespaceURI === nsMc || !node.namespaceURI) && node.localName === "AlternateContent") {
      var branch = selectMcAlternateContentBranch(node, nsMc);
      return branch ? hasContent(branch) : false;
    }
    if ((node.namespaceURI === nsW && (node.localName === "pPr" || node.localName === "rPr")) ||
        node.localName === "oMathParaPr") return false;
    if (/^(oMath|object|drawing|pict|fldChar|fldSimple|br)$/.test(node.localName)) return true;
    for (var index = 0; index < node.childNodes.length; index++) {
      if (hasContent(node.childNodes[index])) return true;
    }
    return false;
  }
  return !hasContent(paragraph);
}

function ommlPackageToPlainText(xml, ordinalOrReplacements, latex) {
  var replacements = Array.isArray(ordinalOrReplacements)
    ? ordinalOrReplacements.slice()
    : [{ ordinal: ordinalOrReplacements, latex: latex }];
  if (replacements.length === 0) return xml;
  replacements.sort(function (a, b) { return b.ordinal - a.ordinal; });
  var nsPkg = "http://schemas.microsoft.com/office/2006/xmlPackage";
  var nsW = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
  var nsM = "http://schemas.openxmlformats.org/officeDocument/2006/math";
  var nsMc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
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
  var maths = collectVisibleParagraphOmaths(documentPart, nsM, nsMc);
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
    var paragraphNode = math.parentNode;
    while (paragraphNode && !(paragraphNode.namespaceURI === nsW && paragraphNode.localName === "p")) paragraphNode = paragraphNode.parentNode;
    if (paragraphNode && rep.latex.slice(0, 2) === "$$" && writerXmlEquationIsStandalone(paragraphNode, math, nsW, nsMc)) {
      centerWriterXmlParagraph(tree, paragraphNode, nsW);
    }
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
    if (container && (container.namespaceURI === nsM || !container.namespaceURI) && container.localName === "oMathPara") {
      replaceOmathInOmathPara(container, math, run, nsM);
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
    replaceOmmlParagraphXml(doc, paragraph, xml, 1);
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
    var tikzTag = "";
    try {
      if (target.InlineShapes && target.InlineShapes.Count === 1) {
        var shape = target.InlineShapes.Item(1);
        tikzTag = readTikzTag(shape);
        var shpRange = shape.Range;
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
    if (tikzTag) throw new Error("The equation span overlaps a TikZ image.");
    latex = String(latex).replace(/\r\n|\n/g, "\r");
    withWriterMutation(doc, target, function () {
      target.Text = latex;
      if (latex.slice(0, 2) === "$$") centerWriterParagraph(doc.Range(start, start + latex.length));
      return doc.Range(start, start + latex.length).Text === latex;
    });
  }
  try {
    var inserted = doc.Range(start, start + latex.length);
    if (latex.slice(0, 2) === "$$") centerWriterParagraph(inserted);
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

function hasAtomicCellBreakAtEnd(doc, paraStart, pEnd) {
  if (!doc || pEnd <= paraStart) return false;
  try {
    var tail = doc.Range(pEnd - 1, pEnd).Text;
    return typeof tail === "string" && tail.length > 1 && /\r\u0007+$/.test(tail);
  } catch (_) {}
  return false;
}

function countOmathsInRange(doc, rangeStart, rangeEnd) {
  if (!doc || typeof rangeStart !== "number" || typeof rangeEnd !== "number" || rangeEnd <= rangeStart) {
    return 0;
  }
  try {
    var range = doc.Range(rangeStart, rangeEnd);
    var targets = findOmmlTargetsInRange(range, doc, false);
    if (targets && targets.length > 0) return targets.length;
    if (range && range.OMaths && typeof range.OMaths.Count === "number") {
      return range.OMaths.Count;
    }
  } catch (_) {}
  return 0;
}

function hasUnexpectedParagraphBreak(doc, rangeStart, rangeEnd, allowTrailingBreak) {
  if (!doc || typeof rangeStart !== "number" || typeof rangeEnd !== "number" || rangeEnd <= rangeStart) {
    return false;
  }
  try {
    var text = doc.Range(rangeStart, rangeEnd).Text;
    if (typeof text !== "string" || !text) return false;
    var limit = allowTrailingBreak ? text.length - 1 : text.length;
    for (var idx = 0; idx < limit; idx++) {
      var ch = text.charAt(idx);
      if (ch === "\r" || ch === "\n") return true;
    }
  } catch (_) {}
  return false;
}

function replaceOmmlParagraphXml(doc, paragraph, rewrittenXml, expectedRemovedCount) {
  var removedCount = typeof expectedRemovedCount === "number" && expectedRemovedCount > 0
    ? expectedRemovedCount
    : 1;
  var pEnd = trimTrailingTableMarkers(doc, paragraph.Start, paragraph.End);
  var origDocEnd = getDocEnd(doc);
  var atomicCellBreak = hasAtomicCellBreakAtEnd(doc, paragraph.Start, pEnd);
  var hadTableMarker = atomicCellBreak || pEnd < paragraph.End;
  var hadTrailingCr = atomicCellBreak;
  if (!hadTrailingCr && pEnd > paragraph.Start) {
    try {
      hadTrailingCr = doc.Range(pEnd - 1, pEnd).Text === "\r";
    } catch (_) {}
  }
  var excludeFinalBreak = hadTrailingCr && (pEnd === origDocEnd || hadTableMarker) && pEnd > paragraph.Start + 1;
  var targetEnd = excludeFinalBreak ? pEnd - 1 : pEnd;
  var omathScanEnd = atomicCellBreak ? targetEnd : pEnd;
  var paragraphTarget = doc.Range(paragraph.Start, targetEnd);
  if (rewrittenXml.indexOf(TIKZ_ALT_PREFIX) !== -1 ||
      (/image\/png/i.test(rewrittenXml) && writerTikzPictures(paragraphTarget, doc).length)) {
    throw new Error("The host cannot replace native equations in this paragraph without reimporting its TikZ images.");
  }
  var preOmmlCount = countOmathsInRange(doc, paragraph.Start, omathScanEnd);
  var expectedPostOmmlCount = preOmmlCount > 0 ? Math.max(0, preOmmlCount - removedCount) : 0;
  withWriterMutation(doc, paragraphTarget, function (transaction) {
    paragraphTarget.InsertXML(rewrittenXml);
    var curEnd = getDocEnd(doc);
    var newTargetEnd = targetEnd + (curEnd - origDocEnd);
    if (newTargetEnd < paragraph.Start || newTargetEnd > curEnd) return false;
    if (transaction.prefix && doc.Range(Math.max(getDocStart(doc), paragraph.Start - 32), paragraph.Start).Text !== transaction.prefix) {
      return false;
    }
    if (transaction.suffix && doc.Range(newTargetEnd, Math.min(curEnd, newTargetEnd + 32)).Text !== transaction.suffix) {
      return false;
    }
    if (excludeFinalBreak) {
      var trimmedBreaks = 0;
      while (trimmedBreaks < 2 && newTargetEnd > paragraph.Start && newTargetEnd <= curEnd) {
        var tailCh = "";
        try { tailCh = doc.Range(newTargetEnd - 1, newTargetEnd).Text; } catch (_) { break; }
        if (tailCh !== "\r" && tailCh !== "\n") break;
        doc.Range(newTargetEnd - 1, newTargetEnd).Delete();
        curEnd = getDocEnd(doc);
        newTargetEnd--;
        trimmedBreaks++;
      }
    } else if (hadTrailingCr && pEnd < origDocEnd && newTargetEnd > paragraph.Start && newTargetEnd <= curEnd) {
      try {
        var tailChar = doc.Range(newTargetEnd - 1, newTargetEnd).Text;
        if (tailChar !== "\r" && tailChar !== "\n") {
          doc.Range(newTargetEnd, newTargetEnd).Text = "\r";
          curEnd = getDocEnd(doc);
          newTargetEnd++;
        }
      } catch (_) {}
    }
    var checkEnd = (excludeFinalBreak && !atomicCellBreak) ? Math.min(curEnd, newTargetEnd + 1) : newTargetEnd;
    var postOmmlCount = countOmathsInRange(doc, paragraph.Start, checkEnd);
    if (preOmmlCount > 0) {
      if (postOmmlCount > expectedPostOmmlCount || postOmmlCount >= preOmmlCount) return false;
    } else if (postOmmlCount > 0) {
      return false;
    }
    if (hasUnexpectedParagraphBreak(doc, paragraph.Start, newTargetEnd, !excludeFinalBreak)) {
      return false;
    }
    return !transaction.sourceIntact();
  });
}


EqnTideModules.register("replacement", "latex_to_equation");
