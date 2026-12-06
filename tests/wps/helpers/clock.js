// Advance scheduled callbacks explicitly; never wait for wall-clock time in tests.
function fakeClock() {
  let now = 0;
  let sequence = 0;
  const pending = new Map();
  const clock = {
    get now() { return now; },
    get pendingCount() { return pending.size; },
    setTimeout(callback, delay = 0) {
      const identifier = ++sequence;
      pending.set(identifier, { callback, due: now + delay });
      return identifier;
    },
    clearTimeout(identifier) { pending.delete(identifier); },
    advance(duration) {
      const limit = now + duration;
      let callbacks = 0;
      while (pending.size) {
        const [identifier, next] = [...pending.entries()]
          .sort((left, right) => left[1].due - right[1].due || left[0] - right[0])[0];
        if (next.due > limit) break;
        if (++callbacks > 10000) throw Error('Unbounded timer scheduling');
        pending.delete(identifier);
        now = next.due;
        next.callback();
      }
      now = limit;
    }
  };
  return clock;
}

// Deliver replies and aborted-request events in any chosen order.
function controlledXhr(clock) {
  const requests = [];
  class MockXhr {
    constructor() { this.headers = {}; this.readyState = 0; this.timeout = 0; }
    open(method, url) { this.method = method; this.url = url; this.readyState = 1; }
    setRequestHeader(name, value) { this.headers[name] = value; }
    send(payload) {
      this.payload = payload;
      requests.push(this);
      if (this.timeout) this.timer = clock.setTimeout(() => {
        if (this.readyState === 4) return;
        this.status = 0;
        this.readyState = 4;
        if (this.ontimeout) this.ontimeout();
        if (this.onreadystatechange) this.onreadystatechange();
      }, this.timeout);
    }
    abort() {
      this.aborted = true;
      clock.clearTimeout(this.timer);
    }
    respond(status, body) {
      clock.clearTimeout(this.timer);
      this.status = status;
      this.responseText = typeof body === 'string' ? body : JSON.stringify(body);
      this.readyState = 4;
      if (this.onreadystatechange) this.onreadystatechange();
    }
  }
  return { MockXhr, requests };
}

module.exports = { fakeClock, controlledXhr };
