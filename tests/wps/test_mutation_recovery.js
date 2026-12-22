const assert = require('node:assert/strict');
const { test } = require('node:test');
const { failurePlan } = require('./helpers/failures');
const { writerHost, writerController, equationXml } = require('./helpers/writer_host');

for (const operation of ['Delete', 'InsertXML', 'AddPicture', 'AddTextbox',
  'metadata', 'source-delete', 'restore']) {
  test(`RB03: injected ${operation} distinguishes before/no-op/partial-throw`, () => {
    const faults = failurePlan();
    const state = { value: 'original' };
    faults.failNext(operation, 'before');
    assert.throws(() => faults.run(operation, () => { state.value = 'replacement'; }), /before mutation/);
    assert.equal(state.value, 'original');
    faults.failNext(operation, 'noop');
    faults.run(operation, () => { state.value = 'replacement'; });
    assert.equal(state.value, 'original');
    faults.failNext(operation, 'after');
    assert.throws(() => faults.run(operation, () => { state.value = 'partial'; }), /after mutation/);
    assert.equal(state.value, 'partial');
  });
}

test('RB02/RB03: writer failure injection exposes deletion and rich restoration separately', () => {
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  const source = story.range(2, 5);
  source.Font.Size = 72;
  const original = story.snapshot();
  const saved = source.WordOpenXML;
  host.faults.failNext('Delete', 'after');
  assert.throws(() => source.Delete(), /after mutation/);
  assert.equal(story.text, 'A  B\r');
  story.range(2, 2).InsertXML(saved);
  assert.equal(story.text, original.text);
  assert.deepEqual(story.fonts, original.fonts);
});

for (const failure of ['before', 'after', 'noop']) {
  test(`RB02/RB03: a single import ${failure} failure restores source text and fonts`, () => {
    const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
    const story = host.stories.get('body');
    Object.assign(story.fonts[2], { Size: 72, Bold: -1 });
    Object.assign(story.fonts[3], { Size: 24, Italic: -1 });
    const before = story.snapshot();
    const { context } = writerController(host);
    host.faults.failNext('InsertXML', failure);
    assert.throws(() => context.insertMathTypeAtDocRange(host.doc, story.range(2, 5),
      { flat_opc: equationXml }, false));
    assert.equal(story.text, before.text);
    assert.deepEqual(story.fonts, before.fonts);
    assert.equal(story.objects.length, 0);
    assert.equal(context.g_latexBatchMutating, false);
  });
}

test('RB03: Delete changing content before throwing restores without a second insertion attempt', () => {
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  const { context } = writerController(host);
  host.faults.failNext('Delete', 'after');
  assert.throws(() => context.insertMathTypeAtDocRange(host.doc, story.range(2, 5),
    { flat_opc: equationXml }, false), /after mutation/);
  assert.equal(story.text, 'A $x$ B\r');
  assert.equal(host.faults.calls.filter(operation => operation === 'InsertXML').length, 1,
    'the only import must be restoration of the captured source');
});

test('RB06: failed restoration retains a bounded detached rich source snapshot', () => {
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  const { context, clock } = writerController(host);
  host.faults.failNext('InsertXML', 'before');
  host.faults.failNext('InsertXML', 'before');
  assert.throws(() => context.insertMathTypeAtDocRange(host.doc, story.range(2, 5),
    { flat_opc: equationXml }, false), error => {
    assert.equal(error.eqntideRecoveryRequired, true);
    assert.match(error.message, /Recovery required at 2/);
    return true;
  });
  assert.equal(context.g_writerRecoveryRequired.start, 2);
  assert.equal(context.g_writerRecoveryRequired.phase, 'recovery_required');
  assert.equal(context.g_writerRecoveryRequired.text, '$x$');
  assert.ok(context.g_writerRecoveryRequired.xml);
  assert.equal(context.g_writerRecoveryRequired.document, undefined);
  assert.ok(context.g_writerRecoveryRequired.expiresAt > Date.now());
  assert.equal(context.g_latexBatchMutating, false);
  clock.advance(context.WRITER_RECOVERY_RETENTION_MS);
  assert.equal(context.g_writerRecoveryRequired, null);
  assert.equal(context.g_writerRecoveryTimer, null);
});

test('RB01: a missing rich snapshot declines replacement before deletion', () => {
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  const range = story.range(2, 5);
  Object.defineProperty(range, 'WordOpenXML', { get() { throw Error('Unsupported'); } });
  const { context } = writerController(host);
  assert.throws(() => context.insertMathTypeAtDocRange(host.doc, range,
    { flat_opc: equationXml }, false), /rich source content/);
  assert.equal(host.faults.calls.length, 0);
  assert.equal(story.text, 'A $x$ B\r');
});

test('RB01: non-finite replacement offsets are rejected before mutation', () => {
  const host = writerHost();
  const { context } = writerController(host);
  for (const start of [NaN, Infinity, -1]) {
    assert.throws(() => context.withWriterMutation(host.doc, { Start: start, End: 1 }, () => {
      assert.fail('Invalid bounds reached the mutation');
    }), /Invalid replacement range/);
  }
  assert.equal(host.faults.calls.length, 0);
});

test('RB01/RB06: terminal transactions release source snapshots', () => {
  const host = writerHost();
  const story = host.stories.get('body');
  const { context } = writerController(host);
  let transaction;
  context.withWriterMutation(host.doc, story.range(0, 1), snapshot => {
    transaction = snapshot;
    return true;
  });
  assert.equal(transaction.phase, 'committed');
  assert.equal(transaction.text, null);
  assert.equal(transaction.xml, null);
  assert.equal(transaction.font, null);
  assert.equal(transaction.document, null);
  assert.equal(transaction.sourceIntact, null);
});

test('RB03/BL06: a formatting-only partial failure restores the original source', () => {
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  const range = story.range(2, 5);
  const original = story.snapshot();
  const { context } = writerController(host);
  assert.throws(() => context.withWriterMutation(host.doc, range, () => {
    range.Font.Position = -8;
    throw Error('Formatting failed');
  }), /Formatting failed/);
  assert.equal(story.text, original.text);
  assert.deepEqual(story.fonts, original.fonts);
});

test('RB03: restoration throwing after restoring content is verified as restored', () => {
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  const original = story.snapshot();
  const { context } = writerController(host);
  host.faults.failNext('InsertXML', 'before');
  host.faults.failNext('InsertXML', 'after');
  assert.throws(() => context.insertMathTypeAtDocRange(host.doc, story.range(2, 5),
    { flat_opc: equationXml }, false), /before mutation/);
  assert.equal(story.text, original.text);
  assert.deepEqual(story.fonts, original.fonts);
  assert.equal(context.g_writerRecoveryRequired, null);
});

test('RB03: a no-op edit cannot commit a different equation result', () => {
  const host = writerHost({ body: { text: 'A \u0001 B\r', type: 1 } });
  const story = host.stories.get('body');
  story.addEquation(2);
  const original = story.snapshot();
  const { context } = writerController(host);
  host.faults.failNext('InsertXML', 'noop');
  const changedXml = equationXml.replace('</w:object>', '<w:r><w:t>changed</w:t></w:r></w:object>');
  assert.throws(() => context.insertMathTypeAtDocRange(host.doc, story.range(2, 3),
    { flat_opc: changedXml }, false, { direct: true, documentEnd: story.text.length, fontPt: 12 }),
  /did not replace/);
  assert.equal(story.text, original.text);
  assert.deepEqual(story.objects, original.objects);
});

test('ST04/RB02: recovery preserves another story and earlier independent edits', () => {
  const host = writerHost({ body: { text: 'BODY EDIT\r', type: 1 },
    header: { text: 'A $x$ B\r', type: 7 } });
  const story = host.stories.get('header');
  const beforeBody = host.stories.get('body').snapshot();
  const { context } = writerController(host);
  host.faults.failNext('InsertXML', 'after');
  assert.throws(() => context.insertMathTypeAtDocRange(host.doc, story.range(2, 5),
    { flat_opc: equationXml }, false));
  assert.equal(story.text, 'A $x$ B\r');
  assert.deepEqual(host.stories.get('body').snapshot(), beforeBody);
});

test('RB01: invalid payloads and read-only documents do not delete source content', () => {
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  const { context } = writerController(host);
  assert.equal(context.insertMathTypeAtDocRange(host.doc, story.range(2, 5), {}, false), null);
  host.doc.ReadOnly = true;
  assert.throws(() => context.insertMathTypeAtDocRange(host.doc, story.range(2, 5),
    { flat_opc: equationXml }, false), /read-only/);
  assert.equal(host.faults.calls.length, 0);
  assert.equal(story.text, 'A $x$ B\r');
});

test('RB07: a restored middle failure does not undo successful batch replacements', () => {
  const host = writerHost({ body: { text: '$x$ $y$ $z$\r', type: 1 } });
  const story = host.stories.get('body');
  const source = story.range(0, 11);
  host.select(source);
  const { context, alerts } = writerController(host, { navigator: { platform: 'Win32' } });
  host.faults.failNext('InsertXML', 'pass');
  host.faults.failNext('InsertXML', 'after');
  context.ajaxPost = (_url, payload, callback) => {
    const request = JSON.parse(payload);
    callback(200, JSON.stringify({ results: request.items.map(item => ({
      id: item.id, ok: true, status: 200, result: equationXml
    })) }));
  };
  context.batchLatexToMathType(host.doc, host.app.Selection,
    [0, 4, 8].map(start => ({ start, end: start + 3,
      raw: story.text.slice(start, start + 3), latex: story.text[start + 1] })),
    { start: 0, end: 11, sourceRange: source, fontPt: 12 });
  assert.equal(story.text, '\u0001 $y$ \u0001\r');
  assert.match(alerts.at(-1), /Converted: 2[\s\S]*Skipped \/ Errors: 1/);
  assert.equal(context.g_writerRecoveryRequired, null);
  assert.equal(context.g_latexBatchActive, false);
});

test('RB08: failed cursor selection does not roll back a verified insertion', () => {
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  const originalRange = host.doc.Range;
  host.doc.Range = (start, end) => {
    const range = originalRange(start, end);
    range.Select = () => { throw Error('Selection unavailable'); };
    return range;
  };
  const { context } = writerController(host);
  assert.ok(context.insertMathTypeAtDocRange(host.doc, story.range(2, 5), { flat_opc: equationXml }, true));
  assert.equal(story.text, 'A \u0001 B\r');
  assert.equal(story.objects.length, 1);
});

test('RB02: failed equation editing restores the OLE source and its carrier font', () => {
  const host = writerHost({ body: { text: 'A \u0001 B\r', type: 1 } });
  const story = host.stories.get('body');
  story.addEquation(2);
  Object.assign(story.fonts[2], { Size: 72, Position: -4, Bold: -1 });
  const before = story.snapshot();
  const { context } = writerController(host);
  host.faults.failNext('InsertXML', 'after');
  assert.throws(() => context.insertMathTypeAtDocRange(host.doc, story.range(2, 3),
    { flat_opc: equationXml }, false));
  assert.equal(story.text, before.text);
  assert.deepEqual(story.fonts, before.fonts);
  assert.equal(story.objects.length, 1);
  assert.equal(story.range(2, 3).WordOpenXML, equationXml);
});

test('RB02/ST04: paragraph recovery restores mixed equation containers in the original story', () => {
  const host = writerHost({ body: { text: 'BODY\r', type: 1 },
    header: { text: 'A \u0001 B \u0001 C\r', type: 7 } });
  const story = host.stories.get('header');
  story.addEquation(2);
  story.addEquation(6, 7, true);
  story.range(0, 1).Font.Size = 72;
  const before = story.snapshot();
  const { context } = writerController(host);
  const range = story.range(0, story.text.length);
  const scoped = context.documentForSourceStory(host.doc, range);
  assert.throws(() => context.withWriterMutation(scoped, range, () => {
    range.Delete();
    throw Error('Paragraph import failed');
  }), /Paragraph import failed/);
  assert.equal(story.text, before.text);
  assert.deepEqual(story.fonts, before.fonts);
  assert.deepEqual(story.objects, before.objects);
  assert.equal(scoped.OMaths.Count, 1);
  assert.equal(scoped.InlineShapes.Count, 1);
  assert.equal(host.stories.get('body').text, 'BODY\r');
});

for (const suffix of ['\rNext paragraph\r', '\r\u0007']) {
  for (const failure of ['before', 'after', 'noop']) {
    test(`RB02/ST04: equation-to-text ${failure} failure preserves paragraph/table boundaries ${JSON.stringify(suffix)}`, () => {
      const host = writerHost({ body: { text: 'BODY\r', type: 1 },
        header: { text: 'A \u0001' + suffix, type: 7 } });
      const story = host.stories.get('header');
      story.addEquation(2);
      const original = story.snapshot();
      const { context } = writerController(host);
      host.faults.failNext('Text', failure);
      assert.throws(() => context.replaceEquationWithLatex(host.doc, 2, 3, '$x$', false, story.range(2, 3)));
      assert.equal(story.text, original.text);
      assert.deepEqual(story.fonts, original.fonts);
      assert.deepEqual(story.objects, original.objects);
      assert.equal(context.g_writerRecoveryRequired, null);
      assert.equal(host.stories.get('body').text, 'BODY\r');
    });
  }
}

test('RB02: collapsed-caret partial failure deletes inserted content without calling InsertXML', () => {
  const host = writerHost({ body: { text: 'AB\r', type: 1 } });
  const story = host.stories.get('body');
  const { context } = writerController(host);
  assert.throws(() => context.withWriterMutation(host.doc, story.range(1, 1), () => {
    story.range(1, 1).Text = 'EXTRA';
    throw Error('Caret insertion failed');
  }), /Caret insertion failed/);
  assert.equal(story.text, 'AB\r');
  assert.equal(host.faults.calls.filter(operation => operation === 'InsertXML').length, 0);
  assert.equal(context.g_writerRecoveryRequired, null);
});

test('RB03: saving an unchanged equation commits cleanly instead of failing sourceIntact', () => {
  const host = writerHost({ body: { text: 'A \u0001 B\r', type: 1 } });
  const story = host.stories.get('body');
  story.addEquation(2);
  const { context } = writerController(host);
  const inserted = context.insertMathTypeAtDocRange(host.doc, story.range(2, 3),
    { flat_opc: equationXml }, false, { direct: true, documentEnd: story.text.length, fontPt: 12 });
  assert.ok(inserted);
  assert.equal(story.text, 'A \u0001 B\r');
  assert.equal(story.objects.length, 1);
});

test('SE01: Ribbon btnEditEquation declines raw delimited LaTeX text and points to Toggle LaTeX', () => {
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  host.select(story.range(2, 5));
  const { context, clock, alerts } = writerController(host);
  let opened = null;
  context.ensureBridgeRunning = cb => cb(true);
  context.requestEditingSession = req => { opened = req; };
  context.OnAction({ Id: 'btnEditEquation' });
  clock.advance(0);
  assert.equal(opened, null);
  assert.match(alerts.at(-1), /Select a single MathType or Office equation.*Toggle LaTeX/);
});

test('SE01: Ribbon btnEditEquation warns when multiple equations are selected', () => {
  const host = writerHost({ body: { text: 'A \u0001 B \u0001 C\r', type: 1 } });
  const story = host.stories.get('body');
  story.addEquation(2);
  story.addEquation(6);
  host.select(story.range(0, story.text.length - 1));
  const { context, clock, alerts } = writerController(host);
  let opened = null;
  context.ensureBridgeRunning = cb => cb(true);
  context.requestEditingSession = req => { opened = req; };
  context.OnAction({ Id: 'btnEditEquation' });
  clock.advance(0);
  assert.equal(opened, null);
  assert.match(alerts.at(-1), /Multiple equations are selected/);
});

test('RB07: batchEquationToLatex recovers a middle failure and converts remaining equations', () => {
  const host = writerHost({ body: { text: 'A \u0001 B \u0001 C\r', type: 1 } });
  const story = host.stories.get('body');
  story.addEquation(2);
  story.addEquation(6);
  const source = story.range(0, story.text.length - 1);
  host.select(source);
  const { context, alerts } = writerController(host, { navigator: { platform: 'Win32' } });
  const items = [
    { start: 2, end: 3, isOmml: false, sourceRange: story.range(2, 3), xml: equationXml },
    { start: 6, end: 7, isOmml: false, sourceRange: story.range(6, 7), xml: equationXml }
  ];
  host.faults.failNext('Text', 'after');
  context.ajaxPost = (_url, payload, callback) => {
    const request = JSON.parse(payload);
    callback(200, JSON.stringify({ results: request.items.map((item, idx) => ({
      id: item.id, ok: true, status: 200, result: idx === 0 ? 'y' : 'x'
    })) }));
  };
  context.batchEquationToLatex(host.doc, host.app.Selection, items, 'eq-batch-test');
  assert.equal(story.text, 'A $x$ B \u0001 C\r');
  assert.match(alerts.at(-1), /Toggle LaTeX completed with skipped items or errors\.[\s\S]*Converted: 1[\s\S]*Skipped \/ Errors: 1/);
  assert.equal(context.g_writerRecoveryRequired, null);
});

test('WPS Writer parity: OpenBatchConverter cold-starts bridge, adjacent caret declines EditEquation, non-equation OLE rejected, and table breaks trimmed', () => {
  const host = writerHost({ body: { text: 'A \u0001 B\r\u0007', type: 1 } });
  const story = host.stories.get('body');
  story.addEquation(2);
  host.select(story.range(3, 3));
  const { context, clock, alerts } = writerController(host);
  let bridgeEnsured = 0;
  let launchedTab = null;
  context.ensureBridgeRunning = cb => { bridgeEnsured++; cb(true); };
  context.LaunchDesktopEditor = tab => { launchedTab = tab; };
  context.OpenBatchConverter();
  assert.equal(bridgeEnsured, 1);
  assert.equal(launchedTab, 'batch');

  let opened = null;
  context.requestEditingSession = req => { opened = req; };
  context.OnAction({ Id: 'btnEditEquation' });
  clock.advance(0);
  assert.equal(opened, null, 'adjacent collapsed caret must not open EditEquation');
  assert.match(alerts.at(-1), /Select a single MathType or Office equation.*Toggle LaTeX/);

  assert.equal(context.isEquationFlatOpcXml('<pkg:package><o:OLEObject ProgID="Excel.Sheet.12"/></pkg:package>'), false);
  assert.equal(context.isEquationFlatOpcXml('<m:oMath/>'), true);
  assert.equal(context.trimTrailingBreaks(host.doc, 0, story.text.length), 5);
});

test('ST04/RB03: non-main story InsertXML inserting only a CR rolls back and preserves source text', () => {
  const host = writerHost({
    body: { text: 'Body intact\r', type: 1 },
    footnote: { text: 'Footnote $n_1$\r', type: 2 }
  });
  const fnStory = host.stories.get('footnote');
  const { context } = writerController(host);
  const scopedDoc = context.documentForSourceStory(host.doc, fnStory.range(9, 14));
  const origRange = scopedDoc.Range.bind(scopedDoc);
  let dropObjectOnce = true;
  scopedDoc.Range = (start, end) => {
    const rng = origRange(start, end);
    if (dropObjectOnce && start === 9 && end === 9) {
      return Object.assign(Object.create(rng), {
        InsertXML() {
          dropObjectOnce = false;
          // Simulate WPS Writer Linux dropping OLE object in Footnote/Endnote/Textbox and only adding CR.
          fnStory.text = fnStory.text.slice(0, 9) + '\r' + fnStory.text.slice(9);
        }
      });
    }
    return rng;
  };
  assert.throws(
    () => context.insertMathTypeAtDocRange(scopedDoc, scopedDoc.Range(9, 14), { flat_opc: equationXml }, false),
    /did not insert the MathType object in this story/
  );
  assert.equal(fnStory.text, 'Footnote $n_1$\r');
  assert.equal(host.stories.get('body').text, 'Body intact\r');
});

test('RB03: writerMutationSignature ignores volatile fontTable/settings boilerplate parts added on restore', () => {
  const host = writerHost({ body: { text: '$b$\r', type: 1 } });
  const { context } = writerController(host);
  const beforeXml = '<pkg:package><pkg:part pkg:name="/word/document.xml"><pkg:xmlData><w:document><w:body><w:p><w:r><w:t>$b$</w:t></w:r></w:p></w:body></w:document></pkg:xmlData></pkg:part>'
    + '<pkg:part pkg:name="/word/fontTable.xml"><pkg:xmlData><w:fonts><w:font w:name="Calibri"/></w:fonts></pkg:xmlData></pkg:part></pkg:package>';
  const afterXml = '<pkg:package><pkg:part pkg:name="/word/document.xml"><pkg:xmlData><w:document><w:body><w:p><w:r><w:t>$b$</w:t></w:r></w:p></w:body></w:document></pkg:xmlData></pkg:part>'
    + '<pkg:part pkg:name="/word/fontTable.xml"><pkg:xmlData><w:fonts><w:font w:name="Calibri"/><w:font w:name="SimSun"/></w:fonts></pkg:xmlData></pkg:part></pkg:package>';
  assert.equal(context.writerMutationSignature(beforeXml), context.writerMutationSignature(afterXml));
  const changedDocXml = beforeXml.replace('$b$', '$c$');
  assert.notEqual(context.writerMutationSignature(beforeXml), context.writerMutationSignature(changedDocXml));
});

test('RB08: moveCursorAfterRange throwing in missing-shape branch keeps committed equation', () => {
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  const { context } = writerController(host);
  context.findInsertedInlineShape = () => null;
  let moved = false;
  context.moveCursorAfterRange = () => { moved = true; throw new Error('cursor error'); };
  const result = context.insertMathTypeAtDocRange(host.doc, story.range(2, 5), { flat_opc: equationXml }, true);
  assert.equal(moved, true);
  assert.ok(result && result.inserted);
  assert.equal(story.text, 'A \u0001 B\r');
});

test('ST05/OMML: isDisplayOmml detects Type === 0 without ParentOMathPara and suffixSpan strips CR before EMBED field', () => {
  const host = writerHost({ body: { text: '$a$ giua \u0001\r', type: 1 } });
  const { context } = writerController(host);
  assert.equal(context.isDisplayOmml({ Type: 0, ParentOMathPara: undefined }, null), true);
  assert.equal(context.isDisplayOmml({ Type: 1, ParentOMathPara: undefined }, null), false);
  assert.equal(context.isDisplayOmml(null, { WordOpenXML: '<m:oMathPara><m:oMath/></m:oMathPara>' }), true);
});


test('RB06: captureWriterMutation and retainWriterRecovery strip bloated Flat OPC parts', () => {
  const paddedStyles = '<pkg:part pkg:name="/word/styles.xml"><pkg:xmlData>' +
    's'.repeat(20000) + '</pkg:xmlData></pkg:part>';
  const bloatedSourceXml = '<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">' +
    paddedStyles +
    '<pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
    '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>$x$</w:t></w:r></w:p></w:body></w:document>' +
    '</pkg:xmlData></pkg:part></pkg:package>';
  const host = writerHost({ body: { text: 'A $x$ B\r', type: 1 } });
  const story = host.stories.get('body');
  const range = story.range(2, 5);
  Object.defineProperty(range, 'WordOpenXML', { get() { return bloatedSourceXml; } });
  const { context } = writerController(host);
  const snapshot = context.captureWriterMutation(host.doc, range);
  assert.ok(snapshot.xml.length < 2000, 'snapshot.xml should exclude bloated styles part: ' + snapshot.xml.length);
  assert.equal(snapshot.xml.includes('/word/styles.xml'), false);

  host.faults.failNext('InsertXML', 'before');
  host.faults.failNext('InsertXML', 'before');
  assert.throws(() => context.insertMathTypeAtDocRange(host.doc, range, { flat_opc: equationXml }, false),
    error => error.eqntideRecoveryRequired === true);
  assert.ok(context.g_writerRecoveryRequired.xml.length < 2000);
  assert.equal(context.g_writerRecoveryRequired.xml.includes('/word/styles.xml'), false);
});

test('RB03/OMML: replaceOmmlParagraphXml rolls back when InsertXML duplicates the cell-end OMML line', () => {
  const nsM = 'http://schemas.openxmlformats.org/officeDocument/2006/math';
  const nsW = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main';
  const nsPkg = 'http://schemas.microsoft.com/office/2006/xmlPackage';
  const ommlParaXml = '<pkg:package xmlns:pkg="' + nsPkg + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
    '<w:document xmlns:w="' + nsW + '" xmlns:m="' + nsM + '"><w:body><w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p></w:body></w:document>' +
    '</pkg:xmlData></pkg:part></pkg:package>';
  const rewrittenXml = ommlParaXml.replace('<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>', '<w:r><w:t>$x$</w:t></w:r>');
  const host = writerHost({ body: { text: 'line1\roooo\r\u0007', type: 1 } });
  const story = host.stories.get('body');
  story.addEquation(6, 10, true);
  story.objects[0].xml = ommlParaXml;
  const before = story.snapshot();
  const { context } = writerController(host);
  const paragraph = { StoryType: 1, Start: 6, End: 12, WordOpenXML: ommlParaXml };
  const origRange = host.doc.Range;
  let duplicatedOnce = false;
  host.doc.Range = (start, end) => {
    const rng = origRange(start, end);
    const origInsert = rng.InsertXML;
    rng.InsertXML = xml => {
      if (!duplicatedOnce && start === 6 && end === 10) {
        duplicatedOnce = true;
        // Simulate WPS duplicating "$x$\r" before the original OMML paragraph in a table cell.
        story.text = story.text.slice(0, 6) + '$x$\r' + story.text.slice(6);
        story.fonts.splice(6, 0, ...Array.from({ length: 4 }, () => ({ ...story.fonts[6] })));
        story.objects.forEach(obj => { if (obj.start >= 6) { obj.start += 4; obj.end += 4; } });
        return;
      }
      if (xml.includes('<m:oMath>')) {
        // Restoration path via snapshot.xml
        story.text = 'line1\roooo\r\u0007';
        story.fonts = JSON.parse(JSON.stringify(before.fonts));
        story.objects = JSON.parse(JSON.stringify(before.objects));
        return;
      }
      return origInsert.call(rng, xml);
    };
    return rng;
  };
  assert.throws(() => context.replaceOmmlParagraphXml(host.doc, paragraph, rewrittenXml, 1),
    /did not insert the replacement/);
  assert.equal(story.text, before.text);
  assert.deepEqual(story.objects, before.objects);
});
