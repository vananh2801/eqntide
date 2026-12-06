const assert = require('node:assert/strict');
const { test } = require('node:test');
const { fakeClock, controlledXhr } = require('./helpers/clock');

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
