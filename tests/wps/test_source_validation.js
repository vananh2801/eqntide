const assert = require('node:assert/strict');
const { test } = require('node:test');
const { writerHost, writerController, equationXml } = require('./helpers/writer_host');
const { setup, settle, flushTimers, MATHTYPE_READY, tagEquation } = require('./test_wps_slides');

for (const kind of ['Writer', 'Slides']) {
  test(`SV06 ${kind}: reordered IDs retain their requested target`, () => {
    const controller = kind === 'Writer' ? writerController(writerHost()).context : setup().c;
    const mapped = controller.strictBatchResults(['a', 'b'], [{ id: 'b', result: 'B' }, { id: 'a', result: 'A' }]);
    assert.equal(mapped.a.result, 'A');
    assert.equal(mapped.b.result, 'B');
  });
  for (const results of [[], [{ id: 'a' }], [{ id: 'a' }, { id: 'a' }], [{ id: 'a' }, { id: 'unknown' }], [{ id: 0 }, { id: 'b' }]]) {
    test(`SV06 ${kind}: reject malformed ID set ${JSON.stringify(results)}`, () => {
      const controller = kind === 'Writer' ? writerController(writerHost()).context : setup().c;
      assert.throws(() => controller.strictBatchResults(['a', 'b'], results), /batch result ID/);
    });
  }
}

test('SV01/SV02 Writer: same-length changes never relocate to a repeated formula', () => {
  const host = writerHost({ body: { text: '$x$ tail $x$\r', type: 1 } });
  const story = host.stories.get('body');
  const { context } = writerController(host);
  const source = context.captureWriterSource(story.range(0, 3), host.doc);
  story.range(0, 3).Text = 'abc';
  assert.throws(() => context.validateWriterSource(source, host.doc), /Source conflict/);
  assert.equal(story.text, 'abc tail $x$\r');
  assert.equal(host.faults.calls.includes('Delete'), false);
});

test('SV01 Writer: changed source on Save leaves all new text untouched', () => {
  const host = writerHost({ body: { text: '$x$ tail\r', type: 1 } });
  const story = host.stories.get('body');
  const { context, alerts } = writerController(host);
  const action = context.beginContinuationSession(story.range(0, 3), true, 'source-test', 'edit');
  story.range(0, 3).Text = 'abc';
  context.HandleSessionResult({ status: 'ready', flat_opc: equationXml }, action);
  assert.equal(story.text, 'abc tail\r');
  assert.equal(story.objects.length, 0);
  assert.equal(action.terminal, true);
  assert.match(alerts.at(-1), /Source conflict/);
});

test('SV03 Writer: moving the active caret does not redirect an anchored Insert', () => {
  const host = writerHost({ body: { text: 'A B\r', type: 1 } });
  const story = host.stories.get('body');
  const { context } = writerController(host);
  const action = context.beginContinuationSession(story.range(1, 1), false, 'pinned', 'insert');
  host.app.Selection = { Range: story.range(3, 3), Start: 3, End: 3, Font: {} };
  context.HandleSessionResult({ status: 'ready', flat_opc: equationXml }, action);
  assert.equal(story.objects[0].start, 1);
});

async function pendingPictureEdit(latex = 'x') {
  const state = setup();
  state.shape = tagEquation(state.host, state.host.addShape(state.host.main, 'picture', 0, 0, 50, 30),
    { mode: 'mathtype', mathml: `<math><mi>${latex}</mi></math>`, latex });
  state.host.selection = state.host.shapeSelection([state.shape]);
  state.c.WaitSession = (_identifier, callback) => { state.save = callback; };
  state.c.EditEquation();
  await settle(state.env);
  assert.equal(typeof state.save, 'function');
  return state;
}

test('SV01/SV02 Slides: edit rejects a mutated source without relocating to an identical nearby equation', async () => {
  const state = await pendingPictureEdit('x');
  const nearby = tagEquation(state.host, state.host.addShape(state.host.main, 'picture', 80, 0, 50, 30),
    { mode: 'mathtype', mathml: '<math><mi>x</mi></math>', latex: 'x' });
  tagEquation(state.host, state.shape, { mode: 'mathtype', mathml: '<math><mi>z</mi></math>', latex: 'z' });
  state.save({ ...MATHTYPE_READY });
  assert.deepEqual(state.host.main.list, [state.shape, nearby]);
  assert.equal(state.c.readMeta(nearby).latex, 'x');
  assert.match(state.env.alerts.at(-1), /Source conflict/);
});

test('SV03 Slides: Save targets the original slide after navigation in the same deck', async () => {
  const state = await pendingPictureEdit('x');
  const other = state.host.addSlide();
  state.host.currentSlide = other;
  state.save({ ...MATHTYPE_READY });
  assert.equal(other.list.length, 0);
  assert.equal(state.host.main.list.length, 1);
  assert.notEqual(state.host.main.list[0], state.shape);
  assert.equal(state.host.main.list[0].kind, 'picture');
});

test('SV03 Slides: a deleted source cannot be replaced', async () => {
  const state = await pendingPictureEdit('x');
  state.shape.Delete();
  state.save({ ...MATHTYPE_READY });
  assert.equal(state.host.main.list.length, 0);
  assert.match(state.env.alerts.at(-1), /Source conflict/);
});

test('SV03 Slides: equal shape IDs on different slides never establish ownership', () => {
  const { c: controller, host, env } = setup();
  const source = host.addShape(host.main, 'picture', 0, 0, 50, 30);
  const other = host.addSlide();
  const collision = host.addShape(other, 'picture', 0, 0, 50, 30);
  collision.Id = source.Id;
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, { slide: other, replaceShape: source }), false);
  assert.deepEqual(host.main.list, [source]);
  assert.deepEqual(other.list, [collision]);
  assert.equal(env.pictureCalls.length, 0);
});

test('SV03 Slides: an unresolved current slide does not fall back to slide one', () => {
  const { c: controller, host } = setup();
  host.currentSlide = null;
  assert.equal(controller.currentSlide(), null);
  assert.equal(controller.shapeSlide({ Parent: null }), null);
});

test('SV04 Slides: metadata changed during an editor session is preserved', async () => {
  const state = setup();
  const source = state.host.addShape(state.host.main, 'picture', 0, 0, 50, 30);
  tagEquation(state.host, source, { mode: 'mathtype', latex: 'x' });
  state.host.selection = state.host.shapeSelection([source]);
  let save;
  state.c.WaitSession = (_identifier, callback) => { save = callback; };
  state.c.EditEquation();
  await settle(state.env);
  tagEquation(state.host, source, { mode: 'mathtype', latex: 'changed' });
  save({ ...MATHTYPE_READY });
  assert.deepEqual(state.host.main.list, [source]);
  assert.equal(state.c.readMeta(source).latex, 'changed');
});

test('SV01 Slides: a conflict after picture preparation removes only the stage', () => {
  const state = setup();
  const source = state.host.addShape(state.host.main, 'textbox', 0, 0, 100, 40);
  source.text = '$x$ tail';
  const snapshot = state.c.captureSlideSource(source);
  const replacer = state.c.spanReplacer(source.TextFrame.TextRange, 0, '$x$');
  const context = { slide: state.host.main, sourceShape: source, sourceSnapshot: snapshot,
    removeSpan: replacer.removeSpan, restoreSpan: replacer.restoreSpan };
  const originalAdd = state.host.main.Shapes.AddPicture;
  state.host.main.Shapes.AddPicture = (...args) => {
    const picture = originalAdd(...args);
    source.text = 'abc tail';
    return picture;
  };
  assert.equal(state.c.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
  assert.equal(source.text, 'abc tail');
  assert.deepEqual(state.host.main.list, [source]);
});

for (const text of ['$x$ tail', 'α 😀\r\n$x$ and $y$']) {
  test(`SV01/CO04 Slides: changed container stops Toggle for ${JSON.stringify(text)}`, async () => {
    const state = setup();
    const shape = state.host.addShape(state.host.main, 'textbox', 0, 0, 100, 40);
    shape.text = text;
    state.host.selection = state.host.shapeSelection([shape]);
    const originalRoute = state.env.route;
    state.env.route = (method, url, body) => {
      if (url.endsWith('/convert/snippets')) shape.text = text.replace('$x$', 'abc');
      return originalRoute(method, url, body);
    };
    state.c.ToggleLatex();
    await settle(state.env);
    flushTimers(state.env);
    await settle(state.env);
    assert.equal(shape.text, text.replace('$x$', 'abc'));
    assert.deepEqual(state.host.main.list, [shape]);
    assert.equal(state.c.g_lastToggleSummary.converted, 0);
    assert.equal(state.c.g_lastToggleSummary.skipped, state.c.g_lastToggleSummary.found);
  });
}

for (const effect of ['Fill', 'Line', 'Glow', 'Reflection', 'Shadow', 'SoftEdgeFormat', 'UnderlineStyle']) {
  test(`CO02/RB01 Slides: unsupported ${effect} declines text before deletion`, () => {
    const { c: controller, host, env } = setup();
    const shape = host.addShape(host.main, 'textbox', 0, 0, 100, 40);
    shape.text = '$x$';
    const font = shape.TextFrame2.TextRange.Characters(1, 1).Font;
    const unsafe = { Fill: { Type: 3 }, Line: { Visible: -1 }, Glow: { Radius: 5 }, Reflection: { Type: 1 },
      Shadow: { Visible: -1 }, SoftEdgeFormat: 2, UnderlineStyle: 3 };
    font[effect] = unsafe[effect];
    assert.throws(() => controller.spanReplacer(shape.TextFrame.TextRange, 0, '$x$'), /cannot be recovered safely/);
    assert.equal(shape.text, '$x$');
    assert.equal(env.faults.calls.includes('text.Delete'), false);
  });
}

test('SV06 Writer: duplicate response IDs stop the actual batch without applying an index fallback', () => {
  const host = writerHost({ body: { text: '$x$ $y$\r', type: 1 } });
  const story = host.stories.get('body');
  const { context, alerts } = writerController(host);
  let pending;
  context.ajaxPost = (url, payload, callback) => {
    if (url.endsWith('/convert/snippets')) pending = { request: JSON.parse(payload), callback };
  };
  const selection = { Range: story.range(0, 7), Start: 0, End: 7 };
  context.batchLatexToMathType(host.doc, selection, [
    { start: 0, end: 3, raw: '$x$', latex: 'x' }, { start: 4, end: 7, raw: '$y$', latex: 'y' }
  ], { sourceRange: selection.Range, start: 0, end: 7 });
  assert.ok(pending);
  const duplicated = { id: pending.request.items[0].id, ok: true, status: 200, result: equationXml };
  pending.callback(200, JSON.stringify({ results: [duplicated, duplicated] }));
  assert.equal(story.text, '$x$ $y$\r');
  assert.equal(story.objects.length, 0);
  assert.equal(context.g_latexBatchActive, false);
  assert.match(alerts.at(-1), /Converted: 0.*Skipped \/ Errors: 2.*Duplicate/s);
});

test('SV05 Writer: relationship renumbering preserves a pending equation but real math changes conflict', () => {
  const host = writerHost({ body: { text: '\u0001\r', type: 1 } });
  const story = host.stories.get('body');
  const { context } = writerController(host);
  const range = story.range(0, 1);
  let identifier = 'rId1';
  let latex = 'x';
  Object.defineProperty(range, 'Duplicate', { get() { return range; } });
  Object.defineProperty(range, 'WordOpenXML', { get() {
    return '<pkg:package><pkg:part pkg:name="/word/document.xml"><m:oMath xmlns:m="urn:math">' +
      '<m:r><m:t>' + latex + '</m:t></m:r></m:oMath></pkg:part><Relationship Id="' + identifier + '"/></pkg:package>';
  } });
  const snapshot = context.captureWriterSource(range, host.doc);
  identifier = 'rId99';
  assert.equal(context.validateWriterSource(snapshot, host.doc), range);
  latex = 'y';
  assert.throws(() => context.validateWriterSource(snapshot, host.doc), /Source conflict/);
});

test('SV02/RB03 Slides: stale text wrappers do not duplicate a committed reverse-order formula', async () => {
  const state = setup();
  const shape = state.host.addShape(state.host.main, 'textbox', 0, 0, 200, 40);
  shape.text = '$x$ and $y$';
  const originalGet = Object.getOwnPropertyDescriptor(shape.TextFrame, 'TextRange').get;
  Object.defineProperty(shape.TextFrame, 'TextRange', { get() {
    const range = originalGet.call(shape.TextFrame);
    const captured = shape.text;
    Object.defineProperty(range, 'Text', { get() { return captured; } });
    return range;
  } });
  state.host.selection = state.host.shapeSelection([shape]);
  state.c.ToggleLatex();
  await settle(state.env);
  flushTimers(state.env);
  await settle(state.env);
  assert.equal(shape.text, ' and ');
  assert.equal(state.host.main.list.filter(item => item.kind === 'picture').length, 2);
  assert.equal(state.c.g_lastToggleSummary.converted, 2);
});

test('SV02 Writer: an invalidated live equation anchor never falls back to identical text', () => {
  const host = writerHost({ body: { text: '$x$ $x$\r', type: 1 } });
  const { context } = writerController(host);
  const item = { start: 0, end: 3, sourceRange: host.stories.get('body').range(0, 3), isOmml: false };
  context.readToggleEquationXml(host.doc, item);
  item.validationRange.End = item.validationRange.Start;
  assert.throws(() => context.readToggleEquationXml(host.doc, item), /original equation anchor changed/);
  assert.equal(host.faults.calls.includes('Delete'), false);
});

test('SV03/RB07 Writer: owner invalidation after one commit reports partial counts once', () => {
  const host = writerHost({ body: { text: '$x$ $y$\r', type: 1 } });
  const story = host.stories.get('body');
  const { context, alerts, clock } = writerController(host);
  context.BATCH_DOM_CHUNK_SIZE = 1;
  let pending;
  context.ajaxPost = (url, payload, callback) => {
    if (url.endsWith('/convert/snippets')) pending = { request: JSON.parse(payload), callback };
  };
  const selection = { Range: story.range(0, 7), Start: 0, End: 7 };
  context.batchLatexToMathType(host.doc, selection, [
    { start: 0, end: 3, raw: '$x$', latex: 'x' }, { start: 4, end: 7, raw: '$y$', latex: 'y' }
  ], { sourceRange: selection.Range, start: 0, end: 7 });
  pending.callback(200, JSON.stringify({ results: pending.request.items.map(item => ({
    id: item.id, ok: true, status: 200, result: equationXml
  })) }));
  assert.equal(story.objects.length, 1);
  host.app.ActiveDocument = writerHost().doc;
  clock.advance(0);
  assert.equal(story.objects.length, 1);
  assert.equal(story.text.startsWith('$x$'), true);
  assert.equal(context.g_latexBatchActive, false);
  assert.equal(alerts.length, 1);
  assert.match(alerts[0], /Found: 2.*Converted: 1.*Skipped \/ Errors: 1/s);
});
