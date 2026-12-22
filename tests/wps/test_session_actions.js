const assert = require('node:assert/strict');
const { test } = require('node:test');
const { fakeClock, controlledXhr } = require('./helpers/clock');
const { writerHost, writerController, equationXml } = require('./helpers/writer_host');
const { setup, MATHTYPE_READY } = require('./test_wps_slides');

function sessionFixture(kind) {
  const clock = fakeClock();
  const transport = controlledXhr(clock);
  let controller;
  let host;
  if (kind === 'Writer') {
    host = writerHost();
    controller = writerController(host, { XMLHttpRequest: class extends transport.MockXhr {
        send(payload) {
          if (this.url.endsWith('/dialog/notify')) {
            this.respond(503, 'offline');
            return;
          }
          super.send(payload);
        }
      },
      setTimeout: clock.setTimeout, clearTimeout: clock.clearTimeout,
      window: { EQNTIDE_BRIDGE_TOKEN: 'controlled-token' } }).context;
  } else {
    const state = setup();
    host = state.host;
    controller = state.c;
    controller.XMLHttpRequest = transport.MockXhr;
    controller.setTimeout = clock.setTimeout;
    controller.clearTimeout = clock.clearTimeout;
  }
  const errors = [];
  const alerts = [];
  controller.reportClientError = details => errors.push(details);
  controller.alert = message => alerts.push(String(message));
  controller.LaunchDesktopEditor = () => {};
  controller.ColdStartDesktopEditor = () => {};
  const requests = transport.requests;
  function latest(path) {
    return requests.filter(request => request.url.endsWith(path)).at(-1);
  }
  function start(identifier) {
    controller.InsertEquation();
    const context = controller.g_currentAction;
    latest('/health').respond(200, { status: 'ok' });
    latest('/session/open').respond(200, { status: 'opened', session_id: identifier });
    return { context, wait: latest('/session/' + identifier + '/wait?timeout=300') };
  }
  function ready(identifier) {
    return kind === 'Writer' ? { status: 'ready', session_id: identifier, flat_opc: equationXml }
      : { ...MATHTYPE_READY, session_id: identifier };
  }
  function committed() { return kind === 'Writer' ? host.stories.get('body').objects.length : host.main.list.length; }
  return { controller, host, clock, requests, errors, alerts, latest, start, ready, committed };
}

for (const kind of ['Writer', 'Slides']) {
  test(`SE07 ${kind}: no active owner reports one error without starting a request`, () => {
    const state = sessionFixture(kind);
    if (kind === 'Writer') state.host.app.ActiveDocument = null;
    else state.host.app.ActivePresentation = null;
    state.controller.InsertEquation();
    assert.equal(state.controller.g_currentAction, null);
    assert.equal(state.requests.length, 0);
    assert.equal(state.alerts.length, 1);
  });

  test(`SE07 ${kind}: Save As preserves the still-open owner`, () => {
    const state = sessionFixture(kind);
    const { context, wait } = state.start('save-as');
    context.document.FullName = '/renamed-document';
    wait.respond(200, state.ready('save-as'));
    assert.equal(context.phase, 'applied');
    assert.equal(state.committed(), 1);
  });

  test(`SE05 ${kind}: an invalid open response clears the action`, () => {
    for (const body of ['{', { status: 'unexpected', session_id: 'invalid' }, { status: 'ok' }]) {
      const state = sessionFixture(kind);
      state.controller.InsertEquation();
      const context = state.controller.g_currentAction;
      state.latest('/health').respond(200, { status: 'ok' });
      state.latest('/session/open').respond(200, body);
      assert.equal(context.phase, 'failed');
      assert.equal(state.controller.g_currentAction, null);
      assert.equal(state.committed(), 0);
      assert.equal(state.alerts.length, 1);
    }
  });

  test(`SE01 ${kind}: an abandoned open response cancels only its own session`, () => {
    const state = sessionFixture(kind);
    const { controller, latest, requests } = state;
    controller.InsertEquation();
    const first = controller.g_currentAction;
    latest('/health').respond(200, { status: 'ok' });
    const firstOpen = latest('/session/open');
    const second = state.start('second');
    firstOpen.respond(200, { status: 'opened', session_id: 'first' });
    assert.equal(first.phase, 'superseded');
    assert.equal(controller.g_currentAction, second.context);
    assert.equal(controller.g_currentWaitXhr, second.wait);
    assert.equal(requests.filter(request => request.url.endsWith('/session/first/cancel')).length, 1);
    second.wait.respond(200, state.ready('second'));
    assert.equal(state.committed(), 1);
  });

  test(`SE02 ${kind}: late callbacks from an aborted wait preserve the newer request`, () => {
    const state = sessionFixture(kind);
    const first = state.start('first');
    const second = state.start('second');
    first.wait.respond(200, state.ready('first'));
    assert.equal(state.controller.g_currentWaitXhr, second.wait);
    assert.equal(state.controller.g_currentAction, second.context);
    assert.equal(state.committed(), 0);
    second.wait.respond(200, state.ready('second'));
    assert.equal(state.committed(), 1);
  });

  test(`SE02 ${kind}: duplicate ready callbacks commit once`, () => {
    const state = sessionFixture(kind);
    const { context, wait } = state.start('duplicate');
    const callback = wait.onreadystatechange;
    wait.respond(200, state.ready('duplicate'));
    callback();
    assert.equal(state.committed(), 1);
    assert.equal(context.phase, 'applied');
    assert.equal(state.controller.g_currentAction, null);
    assert.equal(state.controller.g_currentWaitXhr, null);
  });

  test(`SE03/SE06 ${kind}: normal five-minute timeouts use snapshots and keep one wait active`, () => {
    const state = sessionFixture(kind);
    const { context } = state.start('long');
    for (const snapshotState of ['waiting', 'ready']) {
      state.clock.advance(300000);
      const wait = state.latest('/session/long/wait?timeout=300');
      assert.equal(wait.timeout, 315000);
      wait.respond(200, { status: 'timeout', session_id: 'long' });
      state.latest('/session/long').respond(200, { status: 'ok', state: snapshotState, session_id: 'long' });
      assert.equal(state.committed(), 0, 'a snapshot is not the result contract');
      state.clock.advance(0);
      assert.equal(context.transportFailures, 0);
      assert.equal(state.requests.filter(request => request.url.includes('/wait?') && request.readyState !== 4 && !request.aborted).length, 1);
    }
    state.latest('/session/long/wait?timeout=300').respond(200, state.ready('long'));
    assert.equal(state.committed(), 1);
  });

  test(`SE04 ${kind}: cancellation during snapshot or retry backoff starts no new wait`, () => {
    for (const during of ['snapshot', 'backoff']) {
      const state = sessionFixture(kind);
      const { context, wait } = state.start('cancel');
      if (during === 'snapshot') wait.respond(200, { status: 'timeout', session_id: 'cancel' });
      else wait.respond(0, 'offline');
      const pending = during === 'snapshot' ? state.latest('/session/cancel') : null;
      state.controller.cancelPendingSession();
      if (pending) pending.respond(200, { status: 'ok', state: 'waiting', session_id: 'cancel' });
      state.clock.advance(2000);
      assert.equal(context.phase, 'cancelled');
      assert.equal(state.requests.filter(request => request.url.includes('/wait?')).length, 1);
      assert.equal(state.committed(), 0);
    }
  });

  test(`SE05 ${kind}: transport retry delays are bounded at 250/1000/2000ms`, () => {
    const state = sessionFixture(kind);
    const { context } = state.start('retry');
    let count = 1;
    for (const delay of [250, 1000, 2000]) {
      state.latest('/session/retry/wait?timeout=300').respond(0, 'offline');
      state.clock.advance(delay - 1);
      assert.equal(state.requests.filter(request => request.url.includes('/wait?')).length, count);
      state.clock.advance(1);
      count++;
      assert.equal(state.requests.filter(request => request.url.includes('/wait?')).length, count);
    }
    state.latest('/session/retry/wait?timeout=300').respond(0, 'offline');
    state.clock.advance(2000);
    assert.equal(state.requests.filter(request => request.url.includes('/wait?')).length, 4);
    assert.equal(context.phase, 'failed');
    assert.equal(state.alerts.length, 1);
    assert.equal(state.committed(), 0);
  });

  test(`SE05 ${kind}: client timeout settles once despite readyState firing too`, () => {
    const state = sessionFixture(kind);
    const { context } = state.start('client-timeout');
    state.clock.advance(315000);
    assert.equal(context.transportFailures, 1);
    state.clock.advance(250);
    assert.equal(state.requests.filter(request => request.url.includes('/wait?')).length, 2);
  });

  for (const [status, body] of [[401, { error: 'unauthorized' }], [403, { error: 'forbidden' }],
    [200, '{'], [200, { status: 'unexpected' }]]) {
    test(`SE05 ${kind}: HTTP ${status} / ${JSON.stringify(body)} is terminal without mutation`, () => {
      const state = sessionFixture(kind);
      const { context, wait } = state.start('invalid');
      wait.respond(status, body);
      state.clock.advance(2000);
      assert.equal(context.phase, 'failed');
      assert.equal(state.controller.g_currentAction, null);
      assert.equal(state.controller.g_currentWaitXhr, null);
      assert.equal(state.committed(), 0);
      assert.equal(state.alerts.length, 1);
    });
  }

  test(`SE06 ${kind}: an expired snapshot ends polling`, () => {
    const state = sessionFixture(kind);
    const { context, wait } = state.start('expired');
    wait.respond(200, { status: 'timeout', session_id: 'expired' });
    state.latest('/session/expired').respond(404, { error: 'session not found' });
    state.clock.advance(2000);
    assert.equal(context.phase, 'failed');
    assert.equal(state.requests.filter(request => request.url.includes('/wait?')).length, 1);
  });

  test(`SE07 ${kind}: owner switch then return never revives an invalidated action`, () => {
    const state = sessionFixture(kind);
    const { context, wait } = state.start('owner');
    if (kind === 'Writer') {
      const original = state.host.app.ActiveDocument;
      state.host.app.ActiveDocument = writerHost().doc;
      state.controller.onDocumentChange();
      state.host.app.ActiveDocument = original;
    } else {
      const original = state.host.app.ActivePresentation;
      state.host.app.ActivePresentation = { FullName: '/other.pptx' };
      state.controller.onWindowSelectionChange();
      state.host.app.ActivePresentation = original;
    }
    wait.respond(200, state.ready('owner'));
    assert.equal(context.phase, 'invalidated');
    assert.equal(state.committed(), 0);
  });

  test(`SE08 ${kind}: a busy batch preserves the pending editor and its wait`, () => {
    const state = sessionFixture(kind);
    const active = state.start('busy');
    if (kind === 'Writer') state.controller.g_latexBatchActive = true;
    else state.controller.g_toggleBatchActive = true;
    state.controller.InsertEquation();
    assert.equal(state.controller.g_currentAction, active.context);
    assert.equal(state.controller.g_currentWaitXhr, active.wait);
    assert.equal(active.wait.aborted, undefined);
  });

  test(`SE01 ${kind}: the Ribbon click invalidates an older queued command before dispatch`, () => {
    const state = sessionFixture(kind);
    const calls = [];
    state.controller.InsertEquation = () => calls.push('insert');
    state.controller.EditEquation = () => calls.push('edit');
    state.controller.OnAction({ Id: 'btnInsertEquation' });
    const first = state.controller.g_currentAction;
    state.controller.OnAction({ Id: 'btnEditEquation' });
    const second = state.controller.g_currentAction;
    assert.equal(first.phase, 'superseded');
    assert.equal(second.generation, first.generation + 1);
    assert.deepEqual(calls, []);
    state.clock.advance(0);
    assert.deepEqual(calls, ['edit']);
  });

  test(`SE07 ${kind}: closing the captured owner invalidates before a late Save`, () => {
    const state = sessionFixture(kind);
    const { context, wait } = state.start('closing');
    state.controller.onActionOwnerClose(context.document);
    wait.respond(200, state.ready('closing'));
    assert.equal(context.phase, 'invalidated');
    assert.equal(state.committed(), 0);
  });

  test(`SE07 ${kind}: fresh wrappers for the same owner remain valid`, () => {
    const state = sessionFixture(kind);
    if (kind === 'Writer') {
      const original = state.host.app.ActiveDocument;
      Object.defineProperty(state.host.app, 'ActiveDocument', { get() {
        return { FullName: original.FullName, Content: original.Content, Range: original.Range };
      } });
    } else {
      const original = state.host.app.ActivePresentation;
      Object.defineProperty(state.host.app, 'ActivePresentation', { get() {
        return { ...original, Windows: { Item() { return { HWND: 2001 }; } } };
      } });
      state.host.app.ActiveWindow.HWND = 2001;
    }
    const { context, wait } = state.start('wrappers');
    wait.respond(200, state.ready('wrappers'));
    assert.equal(context.phase, 'applied');
    assert.equal(state.committed(), 1);
  });

  test(`SE08 ${kind}: pending Toggle analysis blocks Insert and Edit without cancelling its health request`, () => {
    const state = sessionFixture(kind);
    if (kind === 'Writer') {
      const story = state.host.stories.get('body');
      story.range(0, story.text.length).Text = '$x$\r';
      state.host.select(story.range(0, 3));
    } else {
      const source = state.host.addShape(state.host.main, 'textbox', 0, 0, 100, 40);
      source.text = '$x$';
      state.host.selection = state.host.shapeSelection([source]);
    }
    state.controller.ToggleLatex();
    const action = state.controller.g_currentAction;
    const health = state.latest('/health');
    state.controller.InsertEquation();
    state.controller.EditEquation();
    assert.equal(state.controller.g_currentAction, action);
    assert.equal(health.aborted, undefined);
    assert.equal(state.requests.length, 1);
  });

  test(`SE05 ${kind}: /session/open accepts both real bridge status "opened" and legacy "ok"`, () => {
    for (const openStatus of ['opened', 'ok']) {
      const state = sessionFixture(kind);
      state.controller.InsertEquation();
      const context = state.controller.g_currentAction;
      state.latest('/health').respond(200, { status: 'ok' });
      state.latest('/session/open').respond(200, { status: openStatus, session_id: 'open-' + openStatus });
      const wait = state.latest('/session/open-' + openStatus + '/wait?timeout=300');
      assert.ok(wait, 'wait request started for status=' + openStatus);
      wait.respond(200, state.ready('open-' + openStatus));
      assert.equal(context.phase, 'applied');
      assert.equal(state.committed(), 1);
    }
  });

  test(`SE07 ${kind}: WindowDeactivate with momentary null active owner does not invalidate`, () => {
    const state = sessionFixture(kind);
    const { context, wait } = state.start('deactivate-null');
    if (kind === 'Writer') {
      const original = state.host.app.ActiveDocument;
      state.host.app.ActiveDocument = null;
      state.controller.onWindowDeactivateOwnerCheck();
      state.host.app.ActiveDocument = original;
    } else {
      const original = state.host.app.ActivePresentation;
      state.host.app.ActivePresentation = null;
      state.controller.onWindowDeactivateOwnerCheck();
      state.host.app.ActivePresentation = original;
    }
    wait.respond(200, state.ready('deactivate-null'));
    assert.equal(context.phase, 'applied');
    assert.equal(state.committed(), 1);
  });

  test(`SE08 ${kind}: ToggleLatex cold-start failure releases busy guard and action slot`, () => {
    const state = sessionFixture(kind);
    if (kind === 'Writer') {
      const story = state.host.stories.get('body');
      story.range(0, story.text.length).Text = '$x$\r';
      state.host.select(story.range(0, 3));
    } else {
      const source = state.host.addShape(state.host.main, 'textbox', 0, 0, 100, 40);
      source.text = '$x$';
      state.host.selection = state.host.shapeSelection([source]);
    }
    state.controller.ToggleLatex();
    for (let attempt = 0; attempt < 35; attempt++) {
      const health = state.latest('/health');
      if (health && health.readyState !== 4) health.respond(0, 'offline');
      state.clock.advance(500);
    }
    assert.equal(state.controller.g_currentAction, null);
    if (kind === 'Writer') assert.equal(state.controller.g_latexBatchActive, false);
    else assert.equal(state.controller.g_toggleBatchActive, false);
  });
}

test('SE07 Writer: owner switch invalidates even when Range.InStory returns true across documents', () => {
  const state = sessionFixture('Writer');
  const docA = state.host.app.ActiveDocument;
  docA.FullName = '/tmp/fileA.docx';
  docA.DocID = -71606991;
  docA.Windows = { Item: () => ({ Hwnd: 23068803 }) };
  const docB = writerHost().doc;
  docB.FullName = '/tmp/fileB.docx';
  docB.DocID = 1877992304;
  docB.Windows = { Item: () => ({ Hwnd: 23068836 }) };
  // Real WPS Writer Linux Range.InStory returns true across different documents
  // that share wdMainTextStory.
  docA.Content.InStory = () => true;
  const origDup = docA.Content.Duplicate;
  Object.defineProperty(docA.Content, 'Duplicate', {
    get() {
      const copy = origDup;
      copy.InStory = () => true;
      return copy;
    }
  });
  const { context, wait } = state.start('cross-doc-instory');
  state.host.app.ActiveDocument = docB;
  state.controller.onDocumentChange();
  wait.respond(200, state.ready('cross-doc-instory'));
  assert.equal(context.phase, 'invalidated');
  assert.equal(state.committed(), 0);
});

for (const kind of ['Writer', 'Slides']) {
  test(`F1 ${kind}: HTTP 401 reloads rotated bridge.token from disk and retries once`, () => {
    const state = sessionFixture(kind);
    let diskToken = 'old-token-1111111111';
    state.controller.g_bridgeToken = diskToken;
    state.controller.wps.FileSystem = { ReadFile: () => diskToken };
    state.controller.wps.Env = { GetHomePath: () => '/home/tester' };
    // Simulate EqnTide restarting and writing a rotated token before next click
    diskToken = 'new-token-2222222222';
    let finalStatus = 0;
    let finalBody = '';
    state.controller.ajaxPost('http://127.0.0.1:17890/analyze/latex', '{}', (status, body) => {
      finalStatus = status;
      finalBody = body;
    });
    const first = state.latest('/analyze/latex');
    assert.equal(first.headers['X-EqnTide-Token'], 'old-token-1111111111');
    first.respond(401, '{"error":"unauthorized"}');
    const retry = state.latest('/analyze/latex');
    assert.notEqual(retry, first);
    assert.equal(retry.headers['X-EqnTide-Token'], 'new-token-2222222222');
    retry.respond(200, '{"ok":true}');
    assert.equal(finalStatus, 200);
    assert.equal(finalBody, '{"ok":true}');
  });

  test(`F1 ${kind} (Windows): HTTP 401 reloads rotated bridge.token via GetHomePath fallback when GetTempPath is customized`, () => {
    const state = sessionFixture(kind);
    const expectedPath = 'C:\\Users\\Anh\\AppData\\Local\\eqntide\\EqnTide\\data\\bridge.token';
    const triedPaths = [];
    let diskToken = 'old-win-token-111111';
    state.controller.navigator = { platform: 'Win32' };
    state.controller.g_bridgeToken = diskToken;
    state.controller.window.EQNTIDE_BRIDGE_TOKEN = diskToken;
    state.controller.wps.Env = {
      GetHomePath: () => 'C:/Users/Anh',
      GetTempPath: () => 'D:\\CustomScratch'
    };
    state.controller.wps.FileSystem = {
      ReadFile: targetPath => {
        triedPaths.push(targetPath);
        if (targetPath === expectedPath) return diskToken + '\n';
        throw new Error('ENOENT');
      }
    };
    diskToken = 'new-win-token-222222';
    let finalStatus = 0;
    state.controller.ajaxPost('http://127.0.0.1:17890/analyze/latex', '{}', status => {
      finalStatus = status;
    });
    const first = state.latest('/analyze/latex');
    assert.equal(first.headers['X-EqnTide-Token'], 'old-win-token-111111');
    first.respond(401, '{"error":"unauthorized"}');
    const retry = state.latest('/analyze/latex');
    assert.notEqual(retry, first);
    assert.equal(retry.headers['X-EqnTide-Token'], 'new-win-token-222222');
    assert.equal(state.controller.window.EQNTIDE_BRIDGE_TOKEN, 'new-win-token-222222');
    assert.ok(triedPaths.includes(expectedPath));
    retry.respond(200, '{"ok":true}');
    assert.equal(finalStatus, 200);
  });

  test(`F1 ${kind} (Windows): HTTP 401 reloads bridge-token.js via script tag when ReadFile returns stale token`, () => {
    const state = sessionFixture(kind);
    const loadedScripts = [];
    state.controller.navigator = { platform: 'Win32' };
    state.controller.g_bridgeToken = 'stale-token-11111111';
    state.controller.window.EQNTIDE_BRIDGE_TOKEN = 'stale-token-11111111';
    state.controller.wps.Env = {
      GetHomePath: () => 'C:/Users/Anh',
      GetTempPath: () => 'C:/Users/Anh/AppData/Local/Temp'
    };
    state.controller.wps.FileSystem = {
      ReadFile: () => 'stale-token-11111111'
    };
    state.controller.document = {
      createElement: tag => ({ tag, parentNode: null }),
      head: {
        appendChild(node) {
          loadedScripts.push(node.src);
          node.parentNode = this;
          state.controller.window.EQNTIDE_BRIDGE_TOKEN = 'script-rotated-token-3333';
          if (typeof node.onload === 'function') node.onload();
        },
        removeChild(node) {
          node.parentNode = null;
        }
      }
    };
    let finalStatus = 0;
    state.controller.ajaxPost('http://127.0.0.1:17890/analyze/latex', '{}', status => {
      finalStatus = status;
    });
    const first = state.latest('/analyze/latex');
    assert.equal(first.headers['X-EqnTide-Token'], 'stale-token-11111111');
    first.respond(401, '{"error":"unauthorized"}');
    const retry = state.latest('/analyze/latex');
    assert.notEqual(retry, first);
    assert.equal(retry.headers['X-EqnTide-Token'], 'script-rotated-token-3333');
    assert.equal(loadedScripts.length, 1);
    assert.match(loadedScripts[0], /^bridge-token\.js\?t=\d+$/);
    retry.respond(200, '{"ok":true}');
    assert.equal(finalStatus, 200);
  });
}

// Writer can persist the embedded payload but collapse its VML preview on import.
const sizedEquation = '<pkg:package><w:r><w:object w:dxaOrig="454" w:dyaOrig="194">' +
  '<v:shape id="eq" type="#eq_type" style="width:22.7pt;height:9.7pt" o:ole="">' +
  '<v:imagedata r:id="image1"/></v:shape><o:OLEObject ProgID="Equation.DSMT4" ShapeID="eq" r:id="ole1"/>' +
  '</w:object></w:r><pkg:binaryData>AQID</pkg:binaryData></pkg:package>';

function sizeFixture() {
  const state = sessionFixture('Writer');
  const story = state.host.stories.get('body');
  const imports = [];
  const before = story.text;
  const { context, wait } = state.start('size');
  function save() {
    const find = state.controller.findInsertedInlineShape;
    state.controller.findInsertedInlineShape = (...args) => {
      imports.push(story.objects[0].xml);
      return find(...args);
    };
    wait.respond(200, { ...state.ready('size'), flat_opc: sizedEquation, width_pt: 22.68, height_pt: 9.69 });
  }
  return { ...state, context, save, story, before, imports };
}

test('Writer repairs a locked zero-sized equation before acknowledging the session', () => {
  const state = sizeFixture();
  const shape = { LockAspectRatio: -1, Width: 0, Height: 0 };
  const writes = [];
  const locked = new Proxy(shape, { set(target, name, value) {
    if (name === 'Width' || name === 'Height') {
      assert.equal(target.LockAspectRatio, 0);
      writes.push(name);
    }
    target[name] = value;
    return true;
  } });
  state.controller.findInsertedInlineShape = (_doc, range, start) => ({ shape: locked, range, start });
  state.save();
  assert.deepEqual(writes, ['Width', 'Height']);
  assert.equal(shape.LockAspectRatio, -1);
  assert.equal(shape.Width, 22.68);
  assert.equal(shape.Height, 9.69);
  assert.equal(state.imports.length, 1);
  assert.equal(state.context.phase, 'applied');
  assert.ok(state.latest('/session/size/ack'));
});

test('Writer leaves a valid size alone and never resizes an adjacent shape', () => {
  for (const adjacent of [false, true]) {
    const state = sizeFixture();
    const shape = { Width: adjacent ? 0 : 23, Height: 10 };
    state.controller.findInsertedInlineShape = (_doc, range, start) =>
      ({ shape, range, start: adjacent ? range.End : start });
    state.save();
    assert.equal(shape.Width, adjacent ? 0 : 23);
    assert.equal(shape.Height, 10);
    assert.equal(state.context.phase, 'applied');
    assert.equal(state.imports.length, 1);
  }
});

for (const persistent of [false, true]) {
  test('Writer zero-size w:pict without an InlineShape: ' + (persistent ? 'rollback' : 'one retry'), () => {
    const state = sizeFixture();
    state.controller.findInsertedInlineShape = () => {
      if (persistent || state.imports.length === 1) {
        state.story.objects[0].xml = '<w:pict><v:shape id="_x0000_s1026" style="height:0pt;width:0pt;" o:ole="t"/>' +
          '<o:OLEObject ProgID="Equation.DSMT4" ShapeID="_x0000_s1026" r:id="rId4"/></w:pict>';
      }
      return null;
    };
    state.save();
    assert.equal(state.imports.length, 2);
    assert.match(state.imports[1], /w:dxaOrig="460" w:dyaOrig="200"/);
    assert.match(state.imports[1], /width:23pt;height:10pt/);
    assert.match(state.imports[1], /<pkg:binaryData>AQID<\/pkg:binaryData>/);
    if (persistent) {
      assert.equal(state.context.phase, 'failed');
      assert.equal(state.latest('/session/size/ack'), undefined);
      assert.equal(state.committed(), 0);
      assert.equal(state.story.text, state.before);
      assert.match(state.alerts[0], /visible equation size/);
    } else {
      assert.ok(state.latest('/session/size/ack'));
      assert.equal(state.committed(), 1);
      assert.equal(state.story.text, '\u0001' + state.before);
    }
  });
}

test('Writer rolls back when WPS silently ignores a single collapsed dimension', () => {
  const state = sizeFixture();
  const shape = { Width: 23, get Height() { return '0'; }, set Height(value) {} };
  state.controller.findInsertedInlineShape = (_doc, range, start) => ({ shape, range, start });
  state.save();
  assert.equal(state.imports.length, 2);
  assert.equal(state.context.phase, 'failed');
  assert.equal(state.latest('/session/size/ack'), undefined);
  assert.equal(state.story.text, state.before);
});

test('Writer batch retry preserves the character after a LaTeX selection', () => {
  const host = writerHost();
  const controller = writerController(host).context;
  const story = host.stories.get('body');
  const suffix = story.text.slice(4);
  let attempts = 0;
  controller.findInsertedInlineShape = () => {
    if (++attempts === 1) story.objects[0].xml = sizedEquation.replace('9.7pt', '0pt');
    return null;
  };
  controller.insertMathTypeAtDocRange(host.doc, host.doc.Range(0, 4), {
    flat_opc: sizedEquation, depth_pt: 2, width_pt: 22.68, height_pt: 9.69
  }, false, { documentEnd: story.text.length, collapsedImport: true, fontPt: 12 });
  assert.equal(attempts, 2);
  assert.equal(story.text, '\u0001' + suffix);
  assert.equal(story.objects.length, 1);
  assert.match(story.objects[0].xml, /width:23pt;height:10pt/);
  assert.match(story.objects[0].xml, /w:position w:val="-4"/);
});
