const assert = require('node:assert/strict');
const { test } = require('node:test');
const { fakeClock, controlledXhr } = require('./helpers/clock');
const { writerHost, writerController, equationXml } = require('./helpers/writer_host');

test('SE01/SE02: requests can complete out of order and deliver late abort events', () => {
  const clock = fakeClock();
  const { MockXhr, requests } = controlledXhr(clock);
  const responses = [];
  for (const name of ['older', 'newer']) {
    const request = new MockXhr();
    request.open('POST', '/session/open');
    request.onreadystatechange = () => responses.push(name);
    request.send(name);
  }
  requests[1].respond(200, { session_id: 'newer' });
  requests[0].abort();
  requests[0].respond(0, 'late abort event');
  assert.deepEqual(responses, ['newer', 'older']);
  assert.equal(requests[0].aborted, true);
});

test('SE03/SE04: server and client timeouts advance without wall-clock sleeps', () => {
  const clock = fakeClock();
  const { MockXhr } = controlledXhr(clock);
  const events = [];
  const request = new MockXhr();
  request.open('GET', '/session/current/wait?timeout=300');
  request.timeout = 315000;
  request.ontimeout = () => events.push('client timeout');
  request.onreadystatechange = () => events.push('completed');
  request.send();
  clock.setTimeout(() => request.respond(200, { status: 'timeout' }), 300000);
  clock.advance(300000);
  assert.deepEqual(events, ['completed']);
  clock.advance(15000);
  assert.deepEqual(events, ['completed'], 'a normal response cancels the transport timer');
  assert.equal(clock.pendingCount, 0);
});

test('SE05: transport timeout can emit both events for settle-once regressions', () => {
  const clock = fakeClock();
  const { MockXhr } = controlledXhr(clock);
  const events = [];
  const request = new MockXhr();
  request.open('GET', '/session/current/wait');
  request.timeout = 315000;
  request.ontimeout = () => events.push('timeout');
  request.onreadystatechange = () => events.push('readyState');
  request.send();
  clock.advance(315000);
  assert.deepEqual(events, ['timeout', 'readyState']);
});


function noticeFixture() {
  const clock = fakeClock();
  const transport = controlledXhr(clock);
  const state = writerController(writerHost(), {
    XMLHttpRequest: transport.MockXhr,
    setTimeout: clock.setTimeout,
    clearTimeout: clock.clearTimeout,
    window: { EQNTIDE_BRIDGE_TOKEN: 'notice-token' }
  });
  let launches = 0;
  state.context.ColdStartDesktopEditor = () => { launches++; };
  return { ...state, ...transport, clock, launches: () => launches };
}

const noticeOptions = {
  code: 'toggle_partial', level: 'warning',
  message: 'Toggle LaTeX completed with skipped items or errors.',
  detail: 'Unsupported equation.', stats: { found: 3, converted: 2, skipped: 1 },
  operation: 'toggle_tex', actionId: 'notice-action'
};
const noticeText = 'Toggle LaTeX completed with skipped items or errors.\n\nFound: 3\nConverted: 2\nSkipped / Errors: 1\n\nUnsupported equation.';

for (const status of [200, 202]) {
  test(`notifyEqnTide: HTTP ${status} suppresses fallback and sends the notice contract`, () => {
    const state = noticeFixture();
    state.context.notifyEqnTide(noticeOptions);
    assert.equal(state.requests.length, 1);
    const request = state.requests[0];
    assert.equal(request.method, 'POST');
    assert.equal(request.url, state.context.BRIDGE_URL + '/dialog/notify');
    assert.equal(request.timeout, 500);
    assert.deepEqual(request.headers, { 'Content-Type': 'application/json', 'X-EqnTide-Token': 'notice-token' });
    assert.deepEqual(JSON.parse(request.payload), {
      source_app: state.context.SOURCE_APP, code: noticeOptions.code, level: 'warning',
      message: noticeOptions.message, detail: noticeOptions.detail, stats: noticeOptions.stats,
      operation: 'toggle_tex', action_id: 'notice-action'
    });
    request.respond(status, {});
    request.onerror();
    state.clock.advance(500);
    assert.deepEqual(state.alerts, []);
    assert.equal(state.launches(), 0);
  });
}

for (const failure of ['offline', 'error', 'timeout', 'throw', 'missing-token', 'missing-xhr', 'disabled']) {
  test(`notifyEqnTide: ${failure} falls back once with standardized English`, () => {
    const state = noticeFixture();
    if (failure === 'disabled') state.context.getBridgeToken = () => { throw Error('token lookup must be bypassed'); };
    if (failure === 'missing-token') state.context.getBridgeToken = () => '';
    if (failure === 'missing-xhr') state.context.XMLHttpRequest = undefined;
    if (failure === 'throw') state.context.XMLHttpRequest = function () { throw Error('offline'); };
    state.context.notifyEqnTide({ ...noticeOptions, allowBridge: failure !== 'disabled' });
    const request = state.requests[0];
    if (failure === 'offline') request.respond(503, {});
    if (failure === 'error') request.onerror();
    state.clock.advance(500);
    if (request) {
      request.onerror();
      request.respond(0, 'late failure');
    }
    assert.deepEqual(state.alerts, [noticeText]);
    assert.equal(state.launches(), 0);
    if (['missing-token', 'missing-xhr', 'disabled'].includes(failure)) assert.equal(state.requests.length, 0);
  });
}

test('notifyEqnTide: defaults level and omits absent optional fields', () => {
  const state = noticeFixture();
  state.context.notifyEqnTide({ code: 'action_busy', message: 'An equation conversion is already running. Wait for it to finish.', detail: null });
  assert.deepEqual(JSON.parse(state.requests[0].payload), {
    source_app: state.context.SOURCE_APP, code: 'action_busy', level: 'info',
    message: 'An equation conversion is already running. Wait for it to finish.'
  });
  assert.equal(state.context.formatEqnTideFallbackNotice({ message: 'Notice.', detail: '' }), 'Notice.');
});

for (const direction of ['latex-to-equation', 'equation-to-latex']) {
  test(`Toggle LaTeX: clean ${direction} batches emit zero notices, requests, or alerts`, () => {
    const state = noticeFixture();
    const context = state.context;
    const host = writerHost({ body: { text: direction === 'latex-to-equation' ? '$x$ $y$\r' : '\u0001 \u0001\r', type: 1 } });
    const story = host.stories.get('body');
    host.select(story.range(0, story.text.length - 1));
    context.wps.Application = host.app;
    context.navigator = { platform: 'Win32' };
    const notices = [];
    const notify = context.notifyEqnTide;
    context.notifyEqnTide = options => { notices.push(options); notify(options); };
    context.ajaxPost = (url, payload, callback) => {
      assert.ok(url.endsWith('/convert/snippets'));
      const request = JSON.parse(payload);
      callback(200, JSON.stringify({ results: request.items.map(item => ({
        id: item.id, ok: true, status: 200, result: direction === 'latex-to-equation' ? equationXml : 'x'
      })) }));
    };
    if (direction === 'latex-to-equation') {
      context.batchLatexToMathType(host.doc, host.app.Selection,
        [{ start: 0, end: 3, raw: '$x$', latex: 'x' }, { start: 4, end: 7, raw: '$y$', latex: 'y' }],
        { start: 0, end: 7, sourceRange: story.range(0, 7), fontPt: 12 });
      assert.equal(story.text, '\u0001 \u0001\r');
    } else {
      story.addEquation(0);
      story.addEquation(2);
      context.batchEquationToLatex(host.doc, host.app.Selection,
        [0, 2].map(start => ({ start, end: start + 1, isOmml: false,
          sourceRange: story.range(start, start + 1), xml: equationXml })), 'silent-batch');
      assert.equal(story.text, '$x$ $x$\r');
    }
    assert.deepEqual(notices, []);
    assert.deepEqual(state.requests, []);
    assert.deepEqual(state.alerts, []);
  });
}
