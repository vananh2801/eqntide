// Bound host API calls in large documents while retaining unsaved equation support.
const assert = require('node:assert/strict');
const { plainTextDocument } = require('./helpers/plain_text_document');
const { test } = require('node:test');
const path = require('node:path');
const vm = require('node:vm');
const { DOMParser, XMLSerializer } = require('@xmldom/xmldom');
const { loadEntry } = require('./entry_scripts');

const equationXml = '<w:p xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"' +
  ' xmlns:o="urn:schemas-microsoft-com:office:office"><w:r><w:object>' +
  '<o:OLEObject ProgID="Equation.DSMT4"/></w:object></w:r></w:p>';

function controller(doc, range) {
  const context = vm.createContext({ console, DOMParser, XMLSerializer });
  loadEntry(context, path.join(__dirname, '../../addins/wps-docs'));
  context.wps = { Application: { ActiveDocument: doc, Selection: { Range: range } } };
  context.wpsLog = () => {};
  return context;
}

function fieldAt(start) {
  return { Code: { StoryType: 1, Start: start + 1, End: start + 22, Text: ' EMBED Equation.DSMT4 ' },
    Result: { StoryType: 1, Start: start + 23, End: start + 25 } };
}

test('selected live fields avoid all document-wide field collections', () => {
  let documentReads = 0;
  let xmlReads = 0;
  const selected = [fieldAt(50000), fieldAt(50050)];
  const range = { StoryType: 1, Start: 50000, End: 50076,
    Fields: { Count: 2, Item: index => selected[index - 1] } };
  const doc = {
    get Fields() { documentReads++; return { Count: 2000, Item: index => fieldAt(index * 50) }; },
    get Content() { documentReads++; return {}; },
    Range(start, end) { return { StoryType: 1, Start: start, End: end,
      get WordOpenXML() { xmlReads++; return equationXml; } }; }
  };
  const context = controller(doc, range);
  const targets = context.findMathTypeFieldTargetsInRange(range, doc);
  assert.deepEqual(Array.from(targets, item => item.start), [50000, 50050]);
  assert.equal(documentReads, 0, 'local discovery must not enumerate the whole document again');
  assert.equal(xmlReads, 2, 'export each selected field once');
});

test('document field fallback visits only the selected neighborhood', () => {
  let itemReads = 0;
  let xmlReads = 0;
  const range = { StoryType: 1, Start: 50000, End: 50076 };
  const doc = {
    Fields: { Count: 2000, Item(index) { itemReads++; return fieldAt(index * 50); } },
    Range(start, end) { return { StoryType: 1, Start: start, End: end,
      get WordOpenXML() { xmlReads++; return equationXml; } }; }
  };
  const context = controller(doc, range);
  const targets = context.findMathTypeFieldTargetsInRange(range, doc);
  assert.deepEqual(Array.from(targets, item => item.start), [50000, 50050]);
  assert.ok(itemReads < 40, 'two selected fields must not require visiting 2000 fields: ' + itemReads);
  assert.equal(xmlReads, 2);
});

for (const name of ['InlineShapes', 'OMaths']) {
  test('bounded document fallback for ' + name, () => {
    let itemReads = 0;
    const range = { StoryType: 1, Start: 50000, End: 50076 };
    const doc = { [name]: { Count: 2000, Item(index) {
      itemReads++;
      return { AlternativeText: 'EqnTide equation',
        Range: { StoryType: 1, Start: index * 50, End: index * 50 + 1 } };
    } } };
    const context = controller(doc, range);
    const targets = name === 'OMaths' ? context.findOmmlTargetsInRange(range, doc)
      : context.findAllEquationTargetsInRange(range, doc);
    assert.deepEqual(Array.from(targets, item => item.start), [50000, 50050]);
    assert.ok(itemReads < 40, 'selected objects must not require a full document walk: ' + itemReads);
  });
}

test('missing inserted shapes do not turn binary search into a full scan', () => {
  let itemReads = 0;
  const shapes = { Count: 2000, Item(index) {
    itemReads++;
    return { Range: { StoryType: 1, Start: index * 50, End: index * 50 + 1 } };
  } };
  const range = { StoryType: 1, Start: 50020, End: 50046, InlineShapes: { Count: 0 } };
  const doc = { InlineShapes: shapes, Content: { InlineShapes: shapes } };
  const context = controller(doc, range);
  assert.equal(context.findInsertedInlineShape(doc, range, 50020), null);
  assert.ok(itemReads < 60, 'a missing shape must not walk two 2000-object collections: ' + itemReads);
});

test('a caret inside an unindexed field resolves through bounded fallback', () => {
  let itemReads = 0;
  const range = { StoryType: 1, Start: 50010, End: 50010 };
  const doc = {
    Fields: { Count: 2000, Item(index) { itemReads++; return fieldAt(index * 50); } },
    Range(start, end) { return { StoryType: 1, Start: start, End: end, WordOpenXML: equationXml }; }
  };
  const context = controller(doc, range);
  const targets = context.findMathTypeFieldTargetsInRange(range, doc);
  assert.deepEqual(Array.from(targets, item => item.start), [50000]);
  assert.ok(itemReads < 40);
});

test('malformed search probes still allow valid equations to be found', () => {
  const shapes = { Count: 2000, Item(index) {
    return { Range: { StoryType: 1, Start: index === 1000 ? NaN : index * 50, End: index * 50 + 1 } };
  } };
  const range = { StoryType: 1, Start: 75000, End: 75001 };
  const doc = { InlineShapes: shapes, OMaths: shapes };
  const context = controller(doc, range);
  assert.equal(context.findInsertedInlineShape(doc, range, 75000).start, 75000);
  assert.deepEqual(Array.from(context.findOmmlTargetsInRange(range, doc), item => item.start), [75000]);
});

test('preformatted collapsed imports never search document-wide shapes', () => {
  let text = '$x$ suffix\r';
  let imported = '';
  let documentShapeReads = 0;
  const doc = plainTextDocument({
    get Content() { return { End: text.length }; },
    get InlineShapes() { documentShapeReads++; return { Count: 0 }; },
    Range(start, end) { return {
      StoryType: 1, Start: start, End: end, Font: { Size: 13 }, InlineShapes: { Count: 0 },
      get Text() { return text.slice(start, end); },
      set Text(value) { text = text.slice(0, start) + value + text.slice(end); },
      Delete() { text = text.slice(0, start) + text.slice(end); },
      InsertXML(xml) { imported = xml; text = text.slice(0, start) + '#\r' + text.slice(end); }
    }; }
  });
  const context = controller(doc, doc.Range(0, 3));
  const xml = '<pkg:package><w:r><w:object w:dxaOrig="224" w:dyaOrig="232">' +
    '<v:shapetype id="_x0000_i1_type"/><v:shape id="_x0000_i1" type="#_x0000_i1_type"' +
    ' style="width:11.2pt;height:11.6pt" o:ole=""><v:imagedata r:id="image1"/></v:shape>' +
    '<o:OLEObject ProgID="Equation.DSMT4" r:id="ole1"/></w:object></w:r></pkg:package>';
  const result = context.insertMathTypeAtDocRange(doc, doc.Range(0, 3), {
    result: xml, width_pt: 11.27, height_pt: 11.54, depth_pt: 2.75
  }, false, { documentEnd: text.length, collapsedImport: true, fontPt: 13, source: '$x$' });
  assert.ok(result);
  assert.equal(text, '# suffix\r', 'preserve prose and remove the imported paragraph break');
  assert.equal(documentShapeReads, 0);
  assert.match(imported, /<w:position w:val="-6"\/>/);
  assert.match(imported, /alt="EqnTide equation"/);
  assert.match(imported, /type="#_x0000_i1_type"/);
});


test('equation discovery compacts bloated Flat OPC parts before DOMParser', () => {
  const paddedStyles = '<pkg:part pkg:name="/word/styles.xml"><pkg:xmlData>' +
    'x'.repeat(20000) + '</pkg:xmlData></pkg:part>';
  const bloatedXml = '<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">' +
    paddedStyles +
    '<pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' + equationXml + '</pkg:xmlData></pkg:part>' +
    '</pkg:package>';
  let parsedMaxLength = 0;
  class TrackingDOMParser extends DOMParser {
    parseFromString(str, type) {
      parsedMaxLength = Math.max(parsedMaxLength, String(str).length);
      return super.parseFromString(str, type);
    }
  }
  const range = {
    StoryType: 1, Start: 0, End: 1,
    InlineShapes: {
      Count: 1,
      Item: () => ({
        Type: 3,
        Range: { StoryType: 1, Start: 0, End: 1, WordOpenXML: bloatedXml }
      })
    }
  };
  const doc = { InlineShapes: range.InlineShapes, OMaths: { Count: 0 }, Fields: { Count: 0 } };
  const context = vm.createContext({ console, DOMParser: TrackingDOMParser, XMLSerializer });
  loadEntry(context, path.join(__dirname, '../../addins/wps-docs'));
  context.wps = { Application: { ActiveDocument: doc, Selection: { Range: range } } };
  context.wpsLog = () => {};
  const targets = context.findAllEquationTargetsInRange(range, doc);
  assert.equal(targets.length, 1);
  assert.ok(parsedMaxLength > 0 && parsedMaxLength < 2000,
    'DOMParser should only receive compacted XML without /word/styles.xml, got ' + parsedMaxLength);
});
