const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { test } = require('node:test');
const { DOMParser } = require('@xmldom/xmldom');
const { fakeClock, controlledXhr } = require('./helpers/clock');
const { writerHost, writerController } = require('./helpers/writer_host');
const { setup: slidesSetup, tagEquation } = require('./test_wps_slides');

const block = name => '\\begin{tikzpicture}\r\\draw (' + name + ');\r\\end{tikzpicture}';
const editorCode = raw => raw.replace(/\r\n?|\v/g, '\n');
const png = '/tmp/eqntide-tikz.png';
const payload = (code) => ({ v: 1, code, template: 'standalone', engine: 'pdflatex', dpi: 300, background: 'transparent' });
const tag = code => 'EqnTideTikZ:' + JSON.stringify(payload(code));
const dimensions = { png_path: png, width_pt: 74.25, height_pt: 35.75 };
const first = block('0,0');
const invalid = block('BAD');
const last = block('1,1');
const flatOpc = '<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage"><pkg:part pkg:name="/word/media/image1.png"><pkg:binaryData>iVBORw0KGgo=</pkg:binaryData></pkg:part></pkg:package>';

function bridge(context, clock, sourceApp) {
  const { MockXhr, requests } = controlledXhr(clock);
  const desktop = [];
  context.XMLHttpRequest = MockXhr;
  context.window = { EQNTIDE_BRIDGE_TOKEN: 'fixture-token' };
  context.LaunchDesktopEditor = id => desktop.push(id);

  const byPath = endpoint => requests.filter(req => new URL(req.url).pathname === endpoint);
  const request = endpoint => {
    const req = byPath(endpoint).find(item => item.readyState !== 4);
    assert.ok(req, 'Missing pending request for ' + endpoint);
    return req;
  };
  function body(endpoint) {
    const req = request(endpoint);
    assert.equal(req.headers['X-EqnTide-Token'], 'fixture-token');
    return JSON.parse(req.payload);
  }
  function start() {
    clock.advance(0);
    request('/health').respond(200, { status: 'ok' });
  }
  function open(operation, data, format, width) {
    const opening = body('/session/open');
    assert.ok(opening.action_id);
    assert.deepEqual(opening, { source_app: sourceApp, action_id: opening.action_id,
      operation, kind: 'tikz', data, format, target_mode: 'tikz', width_pt: width });
    request('/session/open').respond(200, { status: 'opened', session_id: 'tikz-1' });
    assert.deepEqual(desktop, ['tikz-1']);
  }
  function ready(tikzTag = tag(first), extra = {}) {
    request('/session/tikz-1/wait').respond(200, { status: 'ready', session_id: 'tikz-1',
      ...dimensions, depth_pt: 0, tikz_code: first, tikz_tag: tikzTag, ...extra });
  }
  function analyze(text, caret, blocks) {
    assert.deepEqual(body('/analyze/tikz'), { text, caret_utf16: caret });
    let from = 0;
    const matches = blocks.map(raw => {
      const start = text.indexOf(raw, from);
      assert.ok(start >= 0);
      from = start + raw.length;
      return { utf16_start: start, utf16_end: from, raw, code: editorCode(raw) };
    });
    const enclosing = caret === null ? -1 : matches.findIndex(item => item.utf16_start <= caret && item.utf16_end >= caret);
    request('/analyze/tikz').respond(200, { status: 'ok', matches, enclosing_index: enclosing < 0 ? null : enclosing });
  }
  function compile(raw, success) {
    const code = editorCode(raw);
    const posted = body('/tikz/compile');
    assert.ok(posted.action_id);
    assert.deepEqual(posted, { code, action_id: posted.action_id, source_app: sourceApp, operation: 'toggle_tikz' });
    const reply = success
      ? { status: 'ok', ...dimensions, tag: tag(code), code, engine: 'pdflatex', dpi: 300 }
      : { status: 'error', error: 'TikZ command failed', log: 'Compile log' };
    request('/tikz/compile').respond(success ? 200 : 422, reply);
  }
  return { byPath, request, body, start, open, ready, analyze, compile };
}

function writer(text, stories = {}) {
  const host = writerHost({ body: { text, type: 1 }, ...stories });
  const { context, clock } = writerController(host);
  host.doc.PageSetup = { PageWidth: 600, LeftMargin: 60, RightMargin: 90 };
  const http = bridge(context, clock, 'wps_writer');
  const listeners = new Map();
  context.wps.ApiEvent = { Cancel: false, AddApiEventListener: (name, handler) => listeners.set(name, handler) };
  context.initAppEventListeners();
  const story = host.stories.get('body');
  return { context, host, story, http, listeners, clock, click: Id => context.OnAction({ Id }) };
}

function slides() {
  const { c: context, host, env } = slidesSetup({ bridgeNotices: true });
  const clock = fakeClock();
  context.setTimeout = clock.setTimeout;
  context.clearTimeout = clock.clearTimeout;
  const listeners = new Map();
  context.wps.ApiEvent = { AddApiEventListener: (name, handler) => listeners.set(name, handler) };
  context.OnAddinLoad({});
  return { context, host, env, http: bridge(context, clock, 'wps_slides'), listeners, clock,
    click: Id => context.OnAction({ Id }), select: (...shapes) => {
      host.selection = { Type: 2, ShapeRange: { Count: shapes.length, Item: index => shapes[index - 1] } };
    } };
}

const parsedTag = picture => JSON.parse(picture.AlternativeText.slice('EqnTideTikZ:'.length));
const pictureTags = story => story.objects.filter(object => object.picture).map(object => object.alt);

test('Shared and shipped Ribbons place Edit TikZ Image between Insert and Toggle', () => {
  const ribbon = directory => fs.readFileSync(path.join(__dirname, '../../addins', directory, 'ribbon.xml'), 'utf8');
  const source = ribbon('shared/wps');
  assert.equal(ribbon('wps-docs'), source);
  assert.equal(ribbon('wps-slides'), source);
  const xml = new DOMParser().parseFromString(source, 'application/xml');
  const groups = Array.from(xml.getElementsByTagName('group'));
  assert.deepEqual(groups.map(group => group.getAttribute('id')), ['GroupEquation', 'GroupTikz', 'GroupConvert']);
  assert.deepEqual(Array.from(groups[1].getElementsByTagName('button'), button => button.getAttribute('id')),
    ['btnInsertTikz', 'btnEditTikz', 'btnToggleTikz']);
});

function floatingWriter() {
  const env = writer('Anchor text\r');
  const { host, story } = env;
  const shapes = [];
  let nextId = 1;
  function select(...items) {
    host.app.Selection = { Type: 8, Range: story.range(0, 1),
      ShapeRange: { Count: items.length, Item: index => items[index - 1] } };
  }
  function add(type, width, height, anchor) {
    const shape = {
      Type: type, ID: nextId++, Anchor: anchor, AlternativeText: '', Width: width, Height: height,
      Left: 0, Top: 0, RelativeHorizontalPosition: 2, RelativeVerticalPosition: 2,
      WrapFormat: { Type: 0, Side: 0 }, Line: {}, TextFrame: { TextRange: { Font: {}, ParagraphFormat: {} } },
      Select() { select(shape); },
      Delete() { shapes.splice(shapes.indexOf(shape), 1); },
      get ZOrderPosition() { return shapes.indexOf(shape) + 1; },
      ZOrder(direction) {
        assert.equal(direction, 3);
        const index = shapes.indexOf(shape);
        shapes.splice(index, 1);
        shapes.splice(index - 1, 0, shape);
      }
    };
    shapes.push(shape);
    return shape;
  }
  host.doc.Shapes = {
    get Count() { return shapes.length; },
    Item: index => shapes[index - 1],
    AddPicture: (file, link, save, left, top, width, height, anchor) => add(13, width, height, anchor),
    AddTextbox: (orientation, left, top, width, height, anchor) => add(17, width, height, anchor)
  };
  const picture = add(13, 45, 34, story.range(0, 1));
  const other = add(13, 50, 25, story.range(1, 2));
  Object.assign(picture, { AlternativeText: tag(first), Left: -999995, Top: 117,
    RelativeHorizontalPosition: 0, RelativeVerticalPosition: 1, LockAnchor: -1 });
  Object.assign(picture.WrapFormat, { Type: 1, Side: 2, DistanceLeft: 12, DistanceRight: 8 });
  picture.Select();
  return { ...env, picture, other, shapes, select };
}

test('Writer floating edit routes use the captured shape even after a selection change', () => {
  for (const route of ['btnEditTikz', 'btnEditEquation', 'doubleClick']) {
    const { host, picture, other, shapes, listeners, http, click, story } = floatingWriter();
    if (route === 'doubleClick') listeners.get('WindowBeforeDoubleClick')(host.app.Selection);
    else click(route);
    other.Select();
    http.start();
    http.open('edit', tag(first), 'tikz_tag', 45);
    http.ready(tag(last));
    assert.equal(shapes.length, 2);
    assert.equal(shapes[1], other);
    assert.equal(shapes[0].AlternativeText, tag(last));
    assert.equal(shapes[0].Width, dimensions.width_pt);
    for (const prop of ['Left', 'Top', 'RelativeHorizontalPosition', 'RelativeVerticalPosition', 'LockAnchor']) {
      assert.equal(shapes[0][prop], picture[prop]);
    }
    assert.equal(story.text, 'Anchor text\r');
    assert.equal(http.byPath('/session/tikz-1/ack').length, 1);
  }
});

test('Writer toggles only tagged floating shapes and uses edited box text and placement', () => {
  const { picture, other, shapes, click, http, select, story } = floatingWriter();
  select(picture, other);
  click('btnToggleTikz');
  http.start();
  http.request('/tikz/extract').respond(200, { status: 'ok', is_tikz: true, code: first });
  const box = shapes[0];
  assert.equal(box.AlternativeText, 'EqnTideTikZSource');
  assert.equal(box.TextFrame.TextRange.Text, first);
  assert.ok(box.Width >= 156);
  box.TextFrame.TextRange.Text = last + '\r';
  box.Left = 122;
  click('btnToggleTikz');
  http.start();
  const normalized = last.replace(/\r/g, '\n');
  http.analyze(normalized, null, [normalized]);
  http.compile(normalized, true);
  assert.equal(shapes.length, 2);
  assert.equal(shapes[1], other);
  assert.equal(shapes[0].AlternativeText, tag(normalized));
  assert.equal(shapes[0].Left, 122);
  assert.equal(shapes[0].WrapFormat.Side, 2);
  assert.equal(shapes[0].WrapFormat.DistanceLeft, 12);
  assert.equal(story.text, 'Anchor text\r');
});

test('Writer preserves the floating source when editing becomes stale or staging fails', () => {
  for (const fault of ['changed', 'wrongSize', 'delete', 'ignoredDelete']) {
    const { picture, other, shapes, click, http, host } = floatingWriter();
    click('btnEditTikz');
    http.start();
    http.open('edit', tag(first), 'tikz_tag', 45);
    if (fault === 'changed') picture.AlternativeText = tag(invalid);
    if (fault === 'delete') picture.Delete = () => { throw Error('locked picture'); };
    if (fault === 'ignoredDelete') picture.Delete = () => {};
    if (fault === 'wrongSize') {
      const insert = host.doc.Shapes.AddPicture;
      host.doc.Shapes.AddPicture = (...args) => Object.assign(insert(...args), { Width: 1 });
    }
    http.ready(tag(last));
    assert.deepEqual(shapes, [picture, other]);
    assert.equal(http.byPath('/session/tikz-1/ack').length, 0);
    assert.equal(http.byPath('/session/tikz-1/cancel').length, 1);
  }
});

test('Writer retains the verified floating picture when deletion throws after removing its source', () => {
  const { picture, shapes, click, http } = floatingWriter();
  click('btnEditTikz');
  http.start();
  http.open('edit', tag(first), 'tikz_tag', 45);
  const remove = picture.Delete;
  picture.Delete = () => { remove(); throw Error('late error'); };
  http.ready(tag(last));
  assert.equal(shapes.length, 2);
  assert.equal(shapes[0].AlternativeText, tag(last));
  assert.match(http.body('/dialog/notify').detail, /Recovery required/);
});

test('Writer inserts at a floating anchor without deleting the character or the selected shape', () => {
  const { story, host, shapes, click, http } = floatingWriter();
  click('btnInsertTikz');
  http.start();
  http.open('insert', '', 'tikz', 150);
  http.ready();
  assert.equal(story.text, '\u0001Anchor text\r');
  assert.equal(shapes.length, 2);
  assert.equal(host.pictureCalls.length, 1);
});

test('Writer inserts an embedded, baseline-neutral PNG into the story captured by the Ribbon', () => {
  const { host, http, click, story } = writer('body\r', { header: { text: 'Header\r', type: 7 } });
  const header = host.stories.get('header');
  header.fonts[2].Position = -6;
  header.fonts[2].Subscript = true;
  host.select(header.range(2, 2));
  click('btnInsertTikz');
  host.select(story.range(1, 1));
  http.start();
  http.open('insert', '', 'tikz', 150);
  http.ready();
  assert.equal(story.text, 'body\r');
  assert.equal(header.text, 'He\u0001ader\r');
  const picture = header.range(2, 3).InlineShapes.Item(1);
  assert.deepEqual(host.pictureCalls, [{ file: png, link: false, save: true, start: 2, story: 'header' }]);
  assert.deepEqual([picture.Width, picture.Height], [74.25, 35.75]);
  assert.equal(picture.Range.Font.Position, 0);
  assert.equal(picture.Range.Font.Subscript, false);
  assert.deepEqual(parsedTag(picture), payload(first));
  assert.equal(http.byPath('/session/tikz-1/ack').length, 1);
});

test('Writer double-click uses the clicked TikZ image Flat OPC and leaves ordinary pictures alone', () => {
  const { host, context, story, http, listeners } = writer('a\u0001b\u0001c\r');
  story.addPicture(1, tag(invalid), flatOpc);
  story.addPicture(3, 'Ordinary picture', '<png/>');
  const doubleClick = listeners.get('WindowBeforeDoubleClick');
  doubleClick({ Range: story.range(3, 4) });
  assert.equal(context.wps.ApiEvent.Cancel, false);
  assert.equal(http.byPath('/health').length, 0);
  host.select(story.range(5, 5));
  doubleClick({ Range: story.range(1, 2) });
  assert.equal(context.wps.ApiEvent.Cancel, true);
  http.start();
  http.open('edit', flatOpc, 'flat_opc', 24);
  http.ready();
  assert.equal(story.text, 'a\u0001b\u0001c\r');
  assert.equal(story.range(1, 2).InlineShapes.Item(1).AlternativeText, tag(first));
  assert.equal(story.range(3, 4).InlineShapes.Item(1).AlternativeText, 'Ordinary picture');
});

test('Writer Edit uses a TikZ tag when WordOpenXML is unavailable', () => {
  const { host, story, http, click } = writer('a\u0001b\r');
  story.addPicture(1, tag(last), '');
  host.select(story.range(1, 2));
  click('btnEditEquation');
  http.start();
  http.open('edit', tag(last), 'tikz_tag', 24);
  http.ready(null);
  assert.equal(story.text, 'a\u0001b\r');
  assert.equal(story.range(1, 2).InlineShapes.Item(1).AlternativeText, 'EqnTideTikZ:');
  assert.equal(http.byPath('/session/tikz-1/ack').length, 1);
});

test('Writer Edit TikZ Image opens the picture captured at the Ribbon click', () => {
  const { host, story, http, click } = writer('a\u0001b\r');
  story.addPicture(1, tag(last), flatOpc);
  host.select(story.range(1, 2));
  click('btnEditTikz');
  host.select(story.range(0, 0));
  http.start();
  http.open('edit', flatOpc, 'flat_opc', 24);
  http.ready();
  assert.deepEqual(pictureTags(story), [tag(first)]);
  assert.equal(http.byPath('/session/tikz-1/ack').length, 1);
});

test('Writer Edit TikZ Image asks for a single TikZ picture without opening a session', () => {
  for (const [start, end] of [[0, 0], [3, 4], [1, 3]]) {
    const { host, story, http, click, clock, context } = writer('a\u0001\u0001\u0001b\r');
    story.addPicture(1, tag(first), flatOpc);
    story.addPicture(2, tag(last), flatOpc);
    story.addPicture(3, 'Ordinary picture', flatOpc);
    host.select(story.range(start, end));
    click('btnEditTikz');
    host.select(story.range(1, 2));
    clock.advance(0);
    const notice = http.body('/dialog/notify');
    assert.equal(notice.code, 'edit_select_single_tikz');
    assert.equal(notice.level, 'info');
    assert.match(notice.message, /Select a single TikZ image/);
    assert.equal(http.byPath('/health').length, 0);
    assert.equal(http.byPath('/session/open').length, 0);
    assert.equal(context.g_currentAction, null);
  }
});

test('Writer keeps the original tag-only picture when staging or source removal fails', () => {
  for (const fault of ['AddPicture', 'Delete']) {
    const { host, story, http, click } = writer('a\u0001b\r');
    story.addPicture(1, tag(last), '');
    host.select(story.range(1, 2));
    click('btnEditEquation');
    http.start();
    http.open('edit', tag(last), 'tikz_tag', 24);
    host.faults.failNext(fault, fault === 'AddPicture' ? 'after' : 'before');
    http.ready();
    assert.equal(story.text, 'a\u0001b\r');
    assert.deepEqual(pictureTags(story), [tag(last)]);
    assert.equal(http.byPath('/session/tikz-1/ack').length, 0);
    assert.equal(http.byPath('/session/tikz-1/cancel').length, 1);
  }
});

test('Writer Toggle TikZ restores only selected pictures and prioritizes extraction over source blocks', () => {
  const text = '\u0001 \u0001 \u0001 \u0001 ' + invalid + '\r';
  const { host, story, http, click } = writer(text);
  story.addPicture(0, tag(invalid), flatOpc);
  story.addPicture(2, 'ordinary', '<png/>');
  story.addEquation(4);
  story.addPicture(6, tag(last), '');
  host.select(story.range(0, text.length - 1));
  click('btnToggleTikz');
  http.start();
  assert.deepEqual(http.body('/tikz/extract'), { data: tag(last), format: 'tikz_tag' });
  http.request('/tikz/extract').respond(200, { status: 'ok', is_tikz: false });
  assert.deepEqual(http.body('/tikz/extract'), { data: flatOpc, format: 'flat_opc' });
  http.request('/tikz/extract').respond(200, { status: 'ok', is_tikz: true, ...payload(first), tag: tag(first) });
  assert.equal(story.text, first + ' \u0001 \u0001 ' + last + ' ' + invalid + '\r');
  assert.deepEqual(pictureTags(story), ['ordinary']);
  assert.equal(story.objects.filter(object => !object.picture).length, 1);
  assert.equal(http.byPath('/analyze/tikz').length, 0);
  assert.equal(http.byPath('/analyze/latex').length, 0);
});

test('Writer Toggle TikZ compiles UTF-16 spans in reverse and isolates a 422 response', () => {
  const text = '🖊 $x$ ' + first + ' / ' + invalid + ' / ' + last;
  const { host, story, http, click } = writer(text + '\r');
  host.select(story.range(0, text.length));
  click('btnToggleTikz');
  http.start();
  http.analyze(text, null, [first, invalid, last]);
  http.compile(last, true);
  http.compile(invalid, false);
  http.compile(first, true);
  assert.equal(story.text, '🖊 $x$ \u0001 / ' + invalid + ' / \u0001\r');
  assert.deepEqual(pictureTags(story), [tag(editorCode(last)), tag(editorCode(first))]);
  assert.deepEqual(http.body('/dialog/notify').stats, { found: 3, converted: 2, skipped: 1 });
  assert.equal(http.byPath('/session/open').length, 0);
});

test('Writer toggles only the multiline block containing the caret, even with neighboring diagrams', () => {
  const text = first + '\r' + last + '\r';
  for (const caret of [text.indexOf('1,1'), text.length]) {
    const { host, story, http, click } = writer(text);
    host.select(story.range(caret, caret));
    click('btnToggleTikz');
    http.start();
    http.analyze(text, caret, [first, last]);
    if (caret === text.length) {
      assert.equal(http.byPath('/tikz/compile').length, 0);
      assert.equal(story.text, text);
    } else {
      http.compile(last, true);
      assert.equal(http.byPath('/tikz/compile').length, 1);
      assert.equal(story.text, first + '\r\u0001\r');
    }
  }
});

test('Writer Toggle TikZ supplies a caret and rejects a source edited while compilation is pending', () => {
  const text = '🖊 ' + first + ' tail\r';
  const { host, story, http, click } = writer(text);
  host.select(story.range(4, 4));
  click('btnToggleTikz');
  http.start();
  http.analyze(text, 4, [first]);
  const edit = text.indexOf('0,0');
  story.range(edit, edit + 1).Text = '9';
  http.compile(first, true);
  assert.equal(story.text, text.replace('0,0', '9,0'));
  assert.equal(host.pictureCalls.length, 0);
  assert.match(http.body('/dialog/notify').detail, /Source conflict/);
});

test('Writer restores rich TikZ source after a partial PNG insertion', () => {
  const { host, story, http, click } = writer('start ' + first + ' end\r');
  const start = story.text.indexOf(first);
  story.fonts[start + 2].Italic = 1;
  const before = story.snapshot();
  host.select(story.range(start, start + first.length));
  click('btnToggleTikz');
  http.start();
  http.analyze(first, null, [first]);
  host.faults.failNext('AddPicture', 'after');
  http.compile(first, true);
  assert.equal(story.text, before.text);
  assert.deepEqual(story.fonts, before.fonts);
  assert.deepEqual(story.objects, before.objects);
  assert.deepEqual(http.body('/dialog/notify').stats, { found: 1, converted: 0, skipped: 1 });
});

test('Writer Toggle LaTeX leaves a tagged picture with equation-looking text untouched', () => {
  const { host, story, http, click } = writer('a\u0001b\r');
  const tikzTag = tag(block('MathType'));
  story.addPicture(1, tikzTag, flatOpc);
  host.select(story.range(1, 2));
  click('btnToggleLatex');
  http.start();
  http.request('/analyze/latex').respond(200, { status: 'ok', matches: [], is_bare_latex: false });
  assert.equal(story.text, 'a\u0001b\r');
  assert.deepEqual(pictureTags(story), [tikzTag]);
  assert.equal(http.byPath('/tikz/extract').length, 0);
  assert.equal(http.byPath('/convert/snippets').length, 0);
});

test('Slides inserts an embedded PNG at the original slide anchor with a fallback tag', () => {
  const { host, env, http, click, select } = slides();
  const anchor = host.addShape(host.main, 'picture', 83, 96, 80, 20);
  select(anchor);
  click('btnInsertTikz');
  const other = host.addSlide();
  host.currentSlide = other;
  select();
  http.start();
  http.open('insert', '', 'tikz', 320);
  http.ready(null);
  assert.deepEqual(env.pictureCalls, [{ file: png, link: false, save: true, left: 83, top: 96, width: 74.25, height: 35.75 }]);
  assert.equal(host.main.list[0], anchor);
  assert.equal(host.main.list[1].AlternativeText, 'EqnTideTikZ:');
  assert.equal(other.list.length, 0);
  assert.equal(http.byPath('/session/tikz-1/ack').length, 1);
});

test('Slides Edit TikZ Image preserves position and layer for the picture captured at the Ribbon click', () => {
  const { host, http, click, select, listeners, clock } = slides();
  const old = tagEquation(host, host.addShape(host.main, 'picture', 31, 54, 20, 20), { mode: 'mathtype', mathml: '<math/>' });
  old.AlternativeText = tag(last);
  const sibling = host.addShape(host.main, 'picture', 10, 12, 20, 20);
  select(old);
  listeners.get('WindowSelectionChange')();
  clock.advance(0);
  assert.equal(listeners.has('WindowBeforeDoubleClick'), false);
  assert.equal(http.byPath('/health').length, 0);
  click('btnEditTikz');
  select(sibling);
  http.start();
  http.open('edit', tag(last), 'tikz_tag', 20);
  http.ready();
  const [image, rest] = host.main.list;
  assert.equal(rest, sibling);
  assert.equal(host.main.list.includes(old), false);
  assert.deepEqual([image.Left, image.Top, image.Width, image.Height], [31, 54, 74.25, 35.75]);
  assert.deepEqual(parsedTag(image), payload(first));
  assert.equal(http.byPath('/session/tikz-1/ack').length, 1);
});

test('Slides Edit TikZ Image asks for a single TikZ picture without opening a session', () => {
  for (const selected of [[], [1], [0, 2]]) {
    const { host, http, click, select, clock, context } = slides();
    const shapes = Array.from({ length: 3 }, () => host.addShape(host.main, 'picture', 10, 12, 20, 20));
    shapes[0].AlternativeText = tag(first);
    shapes[2].AlternativeText = tag(last);
    select(...selected.map(index => shapes[index]));
    click('btnEditTikz');
    select(shapes[0]);
    clock.advance(0);
    const notice = http.body('/dialog/notify');
    assert.equal(notice.code, 'edit_select_single_tikz');
    assert.equal(notice.level, 'info');
    assert.match(notice.message, /Select a single TikZ image/);
    assert.equal(http.byPath('/health').length, 0);
    assert.equal(http.byPath('/session/open').length, 0);
    assert.equal(context.g_currentAction, null);
  }
});

test('Slides Edit cleans up a partially staged PNG and preserves the source', () => {
  const { host, env, http, click, select } = slides();
  const old = host.addShape(host.main, 'picture', 31, 54, 20, 20);
  old.AlternativeText = tag(last);
  select(old);
  click('btnEditEquation');
  http.start();
  http.open('edit', tag(last), 'tikz_tag', 20);
  env.faults.failNext('AddPicture', 'after');
  http.ready();
  assert.deepEqual(host.main.list, [old]);
  assert.equal(http.byPath('/session/tikz-1/ack').length, 0);
  assert.equal(http.byPath('/session/tikz-1/cancel').length, 1);
});

test('Slides Toggle TikZ prioritizes selected diagrams and ignores ordinary pictures and equations', () => {
  const { host, http, click, select } = slides();
  const image = host.addShape(host.main, 'picture', 31, 54, 20, 20);
  image.AlternativeText = tag(first);
  const otherDiagram = host.addShape(host.main, 'picture', 40, 55, 20, 20);
  otherDiagram.AlternativeText = tag(last);
  const ordinary = host.addShape(host.main, 'picture', 32, 54, 20, 20);
  const equation = tagEquation(host, host.addShape(host.main, 'picture', 20, 30, 20, 20), { mode: 'mathtype', latex: 'x' });
  const box = host.addShape(host.main, 'textbox', 22, 12, 220, 30);
  box.text = invalid;
  select(ordinary, image, equation, box, otherDiagram);
  click('btnToggleTikz');
  http.start();
  assert.deepEqual(http.body('/tikz/extract'), { data: tag(first), format: 'tikz_tag' });
  http.request('/tikz/extract').respond(200, { status: 'ok', is_tikz: true, ...payload(first), tag: tag(first) });
  assert.deepEqual(http.body('/tikz/extract'), { data: tag(last), format: 'tikz_tag' });
  http.request('/tikz/extract').respond(200, { status: 'ok', is_tikz: false });
  const [source, otherSource, ...others] = host.main.list;
  assert.deepEqual([source.Left, source.Top, source.text], [31, 54, first]);
  assert.deepEqual([otherSource.Left, otherSource.Top, otherSource.text], [40, 55, last]);
  assert.deepEqual(others, [ordinary, equation, box]);
  assert.equal(box.text, invalid);
  assert.equal(http.byPath('/analyze/tikz').length, 0);
  assert.equal(http.byPath('/convert/snippets').length, 0);
});

test('Slides Toggle TikZ compiles selected UTF-16 spans and keeps failed blocks as text', () => {
  const { host, http, click, select } = slides();
  const box = host.addShape(host.main, 'textbox', 22, 12, 220, 30);
  const selection = first + ' / ' + invalid + ' / ' + last;
  const prefix = '🖊 $x$ ';
  box.text = prefix + selection + ' outside ' + first;
  select(box);
  host.selection.Type = 3;
  host.selection.TextRange = host.textRange(box, prefix.length, selection.length);
  click('btnToggleTikz');
  http.start();
  http.analyze(selection, null, [first, invalid, last]);
  http.compile(last, true);
  http.compile(invalid, false);
  http.compile(first, true);
  assert.equal(box.text, prefix + ' / ' + invalid + ' /  outside ' + first);
  assert.deepEqual(host.main.list.filter(shape => shape.kind === 'picture').map(parsedTag).map(meta => meta.code).sort(), [editorCode(first), editorCode(last)]);
  assert.deepEqual(http.body('/dialog/notify').stats, { found: 3, converted: 2, skipped: 1 });
});

test('Slides Toggle TikZ at a caret supplies UTF-16 offsets and replaces a TikZ-only text box', () => {
  const { host, http, click, select } = slides();
  const box = host.addShape(host.main, 'textbox', 22, 12, 220, 30);
  const code = block('🖊');
  box.text = code;
  const caret = code.indexOf('🖊') + '🖊'.length;
  select(box);
  host.selection.Type = 3;
  host.selection.TextRange = host.textRange(box, caret, 0);
  click('btnToggleTikz');
  http.start();
  http.analyze(code, caret, [code]);
  http.compile(code, true);
  assert.equal(host.main.list.length, 1);
  assert.equal(host.main.list[0].kind, 'picture');
  assert.equal(host.main.list[0].AlternativeText, tag(editorCode(code)));
});

test('Slides Toggle TikZ ignores a late compile result after the presentation closes', () => {
  const { context, host, http, click, select, listeners } = slides();
  const box = host.addShape(host.main, 'textbox', 22, 12, 220, 30);
  box.text = first;
  select(box);
  click('btnToggleTikz');
  http.start();
  http.analyze(first, null, [first]);
  listeners.get('PresentationClose')(host.app.ActivePresentation);
  http.compile(first, true);
  assert.deepEqual(host.main.list, [box]);
  assert.equal(box.text, first);
  assert.equal(context.g_currentAction, null);
});

test('Slides Toggle LaTeX ignores TikZ pictures even if equation tags are still present', () => {
  const { host, http, click, select, clock } = slides();
  const image = tagEquation(host, host.addShape(host.main, 'picture', 20, 30, 20, 20), { mode: 'mathtype', latex: 'x' });
  image.AlternativeText = tag(first);
  select(image);
  click('btnToggleLatex');
  clock.advance(0);
  assert.equal(http.byPath('/tikz/extract').length, 0);
  assert.equal(http.byPath('/analyze/latex').length, 0);
  assert.deepEqual(host.main.list, [image]);
  assert.equal(image.AlternativeText, tag(first));
});

test('Writer Toggle LaTeX inside floating EqnTideTikZSource box sends box story context and leaves source untouched', () => {
  const boxText = '\\begin{tikzpicture}\r\r\\node at (0,0) {$x^2$};\r\\end{tikzpicture}\r';
  {
    const { host, http, click } = writer('body\r', { box: { text: boxText, type: 5 } });
    const boxStory = host.stories.get('box');
    const caret = boxText.indexOf('x^2');
    host.select(boxStory.range(caret, caret));
    click('btnToggleLatex');
    http.start();
    const analyzeBody = http.body('/analyze/latex');
    assert.equal(analyzeBody.mode, 'caret');
    assert.equal(analyzeBody.text, boxText);
    http.request('/analyze/latex').respond(200, { status: 'ok', matches: [], enclosing_index: null, is_bare_latex: false });
    assert.equal(boxStory.text, boxText);
  }
  {
    const { host, http, click } = writer('body\r', { box: { text: boxText, type: 5 } });
    const boxStory = host.stories.get('box');
    const inner = '\\node at (0,0) {$x^2$};';
    const start = boxText.indexOf(inner);
    host.select(boxStory.range(start, start + inner.length));
    click('btnToggleLatex');
    http.start();
    const analyzeBody = http.body('/analyze/latex');
    assert.equal(analyzeBody.mode, 'delimited');
    assert.equal(analyzeBody.text, boxText);
    assert.equal(analyzeBody.selection_start_utf16, start);
    assert.equal(analyzeBody.selection_end_utf16, start + inner.length);
    http.request('/analyze/latex').respond(200, { status: 'ok', matches: [], enclosing_index: null, is_bare_latex: false });
    assert.equal(boxStory.text, boxText);
  }
});
