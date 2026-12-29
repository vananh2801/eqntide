const assert = require('node:assert/strict');
const { test } = require('node:test');
const { setup, settle, tagEquation, MATHTYPE_READY } = require('./test_wps_slides');

function pictureFixture() {
  const state = setup();
  const source = state.host.addShape(state.host.main, 'picture', 70, 90, 120, 45);
  tagEquation(state.host, source, { mode: 'mathtype', mathml: '<math><mi>old</mi></math>', latex: 'old' });
  state.source = source;
  state.context = { slide: state.host.main, replaceShape: source };
  return state;
}

for (const failure of ['before', 'noop']) {
  test(`RB04: ${failure} picture preparation preserves the original`, () => {
    const { c: controller, env, host, source, context } = pictureFixture();
    env.faults.failNext('AddPicture', failure);
    env.faults.failNext('AddPicture', failure);
    assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
    assert.deepEqual(host.main.list, [source]);
    assert.equal(env.faults.calls.includes('shape.Delete'), false);
    assert.equal(context.mutationPhase, 'restored');
  });
}

test('RB03/RB04: an AddPicture partial throw is cleaned before PNG fallback', () => {
  const { c: controller, env, host, source, context } = pictureFixture();
  env.faults.failNext('AddPicture', 'after');
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), true);
  assert.equal(host.main.list.length, 1);
  assert.notEqual(host.main.list[0], source);
  assert.equal(context.mutationPhase, 'committed');
  assert.equal(env.pictureCalls.length, 2);
});

for (const failure of ['before', 'noop']) {
  test(`RB05: ${failure} source deletion removes the stage and preserves source identity`, () => {
    const { c: controller, env, host, source, context } = pictureFixture();
    const original = source.AlternativeText;
    env.faults.failNext('shape.Delete', failure);
    assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
    assert.deepEqual(host.main.list, [source]);
    assert.equal(source.AlternativeText, original);
    assert.equal(context.mutationPhase, 'restored');
  });
}

test('RB03: a fully completed source Delete followed by an exception commits once', () => {
  const { c: controller, env, host, source, context } = pictureFixture();
  env.faults.failNext('shape.Delete', 'after');
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), true);
  assert.equal(host.main.list.length, 1);
  assert.notEqual(host.main.list[0], source);
  assert.equal(context.mutationPhase, 'committed');
});

test('RB06: failed stage cleanup reports the original target and recovery required', async () => {
  const { c: controller, env, host, source, context } = pictureFixture();
  env.faults.failNext('shape.Delete', 'before');
  env.faults.failNext('shape.Delete', 'before');
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
  assert.equal(context.recoveryRequired, true);
  assert.equal(context.mutationPhase, 'recovery_required');
  assert.equal(host.main.list.includes(source), true);
  assert.equal(host.main.list.length, 2);
  await settle(env);
  assert.match(env.alerts.at(-1), /^Failed to insert equation\.\n\n/);
  assert.match(env.alerts.at(-1), new RegExp('Shape ' + source.Id + ' on slide ' + host.main.SlideID));
});

test('RB01: metadata must be verifiable before the source is removed', () => {
  const { c: controller, host, source, context } = pictureFixture();
  const originalAdd = host.main.Shapes.AddPicture;
  host.main.Shapes.AddPicture = (...args) => {
    const stage = originalAdd(...args);
    Object.defineProperty(stage, 'AlternativeText', { get() { return ''; }, set() { throw Error('Alt unavailable'); } });
    stage.Tags.Add = () => { throw Error('Tags unavailable'); };
    return stage;
  };
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
  assert.deepEqual(host.main.list, [source]);
});

for (const failure of ['before', 'after', 'noop']) {
  test(`RB04: ${failure} textbox preparation leaves the picture intact`, () => {
    const { c: controller, env, host, source } = pictureFixture();
    env.faults.failNext('AddTextbox', failure);
    const summary = controller.newSummary();
    controller.applyEquationShapeToLatex(source, controller.readMeta(source), 'x', summary, 'failure-case', false);
    assert.equal(summary.converted, 0);
    assert.equal(summary.skipped, 1);
    assert.deepEqual(host.main.list, [source]);
  });
}

test('RB08: optional selection and refresh failures leave a committed replacement successful', () => {
  const { c: controller, host, context } = pictureFixture();
  const originalAdd = host.main.Shapes.AddPicture;
  host.main.Shapes.AddPicture = (...args) => {
    const stage = originalAdd(...args);
    stage.Select = () => { throw Error('Select failed'); };
    return stage;
  };
  context.afterInsert = () => { throw Error('Refresh failed'); };
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), true);
  assert.equal(host.main.list.length, 1);
});

for (const kind of ['group', 'link', 'action', 'animation', 'unknown-animation-api']) {
  test(`CO02/RB01: ${kind} targets are declined before staging`, () => {
    const { c: controller, env, host, source, context } = pictureFixture();
    if (kind === 'group') source.Type = 6;
    if (kind === 'link') source.Type = 11;
    if (kind === 'action') source.ActionSettings = { Item() { return { Action: 7 }; } };
    if (kind === 'animation') host.main.TimeLine.MainSequence = { Count: 1, Item() { return { Shape: source }; } };
    if (kind === 'unknown-animation-api') delete host.main.TimeLine;
    assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
    assert.equal(env.pictureCalls.length, 0);
    assert.deepEqual(host.main.list, [source]);
  });
}

test('CO02: picture replacement preserves rotation, flips and stacking order', () => {
  const { c: controller, host, source, context } = pictureFixture();
  const foreground = host.addShape(host.main, 'textbox', 0, 0, 50, 50);
  source.Rotation = 42;
  source.HorizontalFlip = -1;
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), true);
  assert.equal(host.main.list[1], foreground);
  assert.equal(host.main.list[0].Rotation, 42);
  assert.equal(host.main.list[0].HorizontalFlip, -1);
});

function textFixture(partial) {
  const state = setup();
  const source = state.host.addShape(state.host.main, 'textbox', 10, 20, 200, 40);
  source.text = 'A $xy$ tail';
  const full = source.TextFrame.TextRange;
  full.Font.Size = 72;
  full.Characters(4, 1).Font.Italic = -1;
  full.Characters(5, 1).Font.Color.RGB = 0xff0000;
  const originalFonts = JSON.parse(JSON.stringify(source.fonts));
  if (partial) {
    const originalGet = Object.getOwnPropertyDescriptor(source.TextFrame, 'TextRange').get;
    Object.defineProperty(source.TextFrame, 'TextRange', { get() {
      const current = originalGet.call(source.TextFrame);
      const originalCharacters = current.Characters.bind(current);
      current.Characters = (start, count) => {
        const range = originalCharacters(start, count);
        if (start === 3 && count === 4) range.Delete = () => {
          originalCharacters(start, 2).Delete();
          throw Error('Partial text deletion');
        };
        return range;
      };
      return current;
    } });
  }
  const replacer = state.c.spanReplacer(full, 2, '$xy$');
  state.source = source;
  state.originalFonts = originalFonts;
  state.context = { slide: state.host.main, sourceShape: source,
    removeSpan: replacer.removeSpan, restoreSpan: replacer.restoreSpan };
  return state;
}

test('RB01: unresolved per-character fonts decline text replacement before deletion', () => {
  const { c: controller, host, env } = setup();
  const source = host.addShape(host.main, 'textbox', 0, 0, 100, 40);
  source.text = '$x$';
  source.TextFrame.TextRange.Characters(1, 1).Font.Size = 9999999;
  assert.throws(() => controller.spanReplacer(source.TextFrame.TextRange, 0, '$x$'), /formatting safely/);
  assert.equal(source.text, '$x$');
  assert.equal(env.faults.calls.includes('text.Delete'), false);
});

for (const failure of ['before', 'noop', 'partial']) {
  test(`RB02/RB03: ${failure} text deletion restores rich source without duplicates`, () => {
    const { c: controller, env, host, source, context, originalFonts } = textFixture(failure === 'partial');
    if (failure !== 'partial') env.faults.failNext('text.Delete', failure);
    assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
    assert.equal(source.text, 'A $xy$ tail');
    assert.deepEqual(source.fonts, originalFonts);
    assert.deepEqual(host.main.list, [source]);
    assert.equal(context.recoveryRequired, undefined);
  });
}

test('RB06: failed rich-text restoration still attempts removal of the staged picture', () => {
  const { c: controller, env, host, source, context } = textFixture(true);
  env.faults.failNext('Text', 'before');
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
  assert.equal(context.recoveryRequired, true);
  assert.deepEqual(host.main.list, [source]);
});

test('RB07: a recoverable middle picture failure allows the other formulas to commit', async () => {
  const { c: controller, env, host } = setup();
  const source = host.addShape(host.main, 'textbox', 10, 20, 200, 40);
  source.text = '$a$ $b$ $c$';
  const originalAdd = host.main.Shapes.AddPicture;
  host.main.Shapes.AddPicture = (path, ...args) => {
    if (path.includes('_b.')) throw Error('Middle item failed');
    return originalAdd(path, ...args);
  };
  host.selection = host.shapeSelection([source]);
  controller.ToggleLatex();
  await settle(env);
  assert.equal(source.text, ' $b$ ');
  assert.equal(controller.g_lastToggleSummary.converted, 2);
  assert.equal(controller.g_lastToggleSummary.skipped, 1);
  assert.equal(host.main.list.filter(shape => shape.kind === 'picture').length, 2);
});

test('RB06: recovery-required stops before mutating another selected equation', async () => {
  const state = pictureFixture();
  const { c: controller, env, host, source } = state;
  const second = host.addShape(host.main, 'picture', 10, 20, 40, 20);
  tagEquation(host, second, { mode: 'mathtype', mathml: '<math/>', latex: 'second' });
  env.faults.failNext('shape.Delete', 'before');
  env.faults.failNext('shape.Delete', 'before');
  host.selection = host.shapeSelection([source, second]);
  controller.ToggleLatex();
  await settle(env);
  assert.equal(controller.g_lastToggleSummary.recoveryRequired, true);
  assert.equal(controller.g_lastToggleSummary.converted, 0);
  assert.equal(controller.g_lastToggleSummary.skipped, 2);
  assert.equal(host.main.list.includes(second), true);
  assert.equal(host.main.list.filter(shape => shape.kind === 'textbox').length, 1);
});

for (const property of ['Rotation', 'HorizontalFlip', 'VerticalFlip']) {
  test(`CO02/RB01: a no-op ${property} on the stage preserves the original source`, () => {
    const { c: controller, host, source, context } = pictureFixture();
    source[property] = property === 'Rotation' ? 42 : -1;
    const originalAdd = host.main.Shapes.AddPicture;
    host.main.Shapes.AddPicture = (...args) => {
      const stage = originalAdd(...args);
      Object.defineProperty(stage, property, { get() { return 0; }, set() {} });
      return stage;
    };
    assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
    assert.deepEqual(host.main.list, [source]);
    assert.equal(source[property], property === 'Rotation' ? 42 : -1);
    assert.match(context.errorMessage, /placement could not be verified/);
  });
}

test('CO02: boolean flip wrappers are copied and verified before source deletion', () => {
  const { c: controller, host, source, context } = pictureFixture();
  source.HorizontalFlip = true;
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), true);
  assert.equal(host.main.list[0].HorizontalFlip, -1);
});

for (const property of ['Left', 'Top']) {
  test(`CO02/RB01: wrong prepared ${property} preserves the original picture`, () => {
    const { c: controller, host, source, context } = pictureFixture();
    const originalAdd = host.main.Shapes.AddPicture;
    host.main.Shapes.AddPicture = (...args) => {
      const stage = originalAdd(...args);
      stage[property] += 10;
      return stage;
    };
    assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
    assert.deepEqual(host.main.list, [source]);
    assert.match(context.errorMessage, /position could not be verified/);
  });
}

test('CO02: Flip mutating Rotation is handled by flipping before final Rotation assignment', () => {
  const { c: controller, host, source, context } = pictureFixture();
  source.Rotation = 30;
  source.HorizontalFlip = -1;
  const originalAdd = host.main.Shapes.AddPicture;
  host.main.Shapes.AddPicture = (...args) => {
    const stage = originalAdd(...args);
    const originalFlip = stage.Flip.bind(stage);
    stage.Flip = dir => {
      originalFlip(dir);
      stage.Rotation = (360 - stage.Rotation) % 360;
    };
    return stage;
  };
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), true);
  assert.equal(host.main.list[0].Rotation, 30);
  assert.equal(host.main.list[0].HorizontalFlip, -1);
});

test('RB01/RB02: boolean Bold/Italic font wrappers are captured and restored cleanly', () => {
  const { c: controller, host, env } = setup();
  const source = host.addShape(host.main, 'textbox', 10, 20, 200, 40);
  source.text = 'A $x$ B';
  const full = source.TextFrame.TextRange;
  full.Characters(3, 1).Font.Bold = true;
  full.Characters(3, 1).Font.Italic = false;
  const replacer = controller.spanReplacer(full, 2, '$x$');
  env.faults.failNext('text.Delete', 'noop');
  const context = { slide: host.main, sourceShape: source,
    removeSpan: replacer.removeSpan, restoreSpan: replacer.restoreSpan };
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
  assert.equal(source.text, 'A $x$ B');
  assert.equal(context.recoveryRequired, undefined);
});

test('CO02: multiline LaTeX normalizes LF to CR in addLatexTextbox', () => {
  const { c: controller, host, source } = pictureFixture();
  const summary = controller.newSummary();
  const originalAddTextbox = host.main.Shapes.AddTextbox;
  host.main.Shapes.AddTextbox = (...args) => {
    const box = originalAddTextbox(...args);
    Object.defineProperty(box.TextFrame.TextRange, 'Text', {
      get() { return box.text; },
      set(val) { box.text = String(val).replace(/\r\n|\n/g, '\r'); }
    });
    return box;
  };
  controller.applyEquationShapeToLatex(source, controller.readMeta(source), 'a\\\nb', summary, 'multiline', false);
  assert.equal(summary.converted, 1);
  assert.equal(host.main.list[0].text, '$$a\\\rb$$');
});

test('RB04: EMF with bad dimensions is cleaned up and falls back to PNG', () => {
  const { c: controller, env, host, source, context } = pictureFixture();
  const originalAdd = host.main.Shapes.AddPicture;
  host.main.Shapes.AddPicture = (filePath, ...args) => {
    const stage = originalAdd(filePath, ...args);
    if (String(filePath).endsWith('.emf')) Object.defineProperty(stage, 'Width', { get() { return 999; }, set() {} });
    return stage;
  };
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), true);
  assert.equal(env.pictureCalls.length, 2);
  assert.equal(host.main.list.length, 1);
  assert.notEqual(host.main.list[0], source);
});

test('RB06: directShapes recovery-required stops before converting mathmlShapeItems', async () => {
  const state = pictureFixture();
  const { c: controller, env, host, source } = state;
  const mathmlOnly = host.addShape(host.main, 'picture', 10, 20, 40, 20);
  tagEquation(host, mathmlOnly, { mode: 'mathtype', mathml: '<math><mi>z</mi></math>', latex: '' });
  env.faults.failNext('shape.Delete', 'before');
  env.faults.failNext('shape.Delete', 'before');
  host.selection = host.shapeSelection([source, mathmlOnly]);
  controller.ToggleLatex();
  await settle(env);
  assert.equal(controller.g_lastToggleSummary.recoveryRequired, true);
  assert.equal(env.requests.filter(r => r.url.endsWith('/convert/snippets')).length, 0);
  assert.equal(host.main.list.includes(mathmlOnly), true);
});


test('RB02/CB04: spanReplacer snapshots uniform runs in O(runs) instead of per-character when Runs() is available', () => {
  const { c: controller, host, env } = setup();
  const source = host.addShape(host.main, 'textbox', 10, 20, 200, 40);
  const longLatex = '$' + 'x'.repeat(120) + '$';
  source.text = 'Intro ' + longLatex + ' tail';
  const full = source.TextFrame.TextRange;
  full.Font.Size = 24;
  // Color/bold split inside the formula: [6..46), [46..86), [86..128)
  for (let i = 40; i < 80; i++) full.Characters(6 + i + 1, 1).Font.Bold = -1;
  for (let i = 80; i < longLatex.length; i++) full.Characters(6 + i + 1, 1).Font.Color.RGB = 0x008800;
  const originalFonts = JSON.parse(JSON.stringify(source.fonts));

  let charCallCount = 0;
  const origChars = full.Characters.bind(full);
  full.Characters = (from, count) => {
    charCallCount++;
    return origChars(from, count);
  };
  full.Runs = (from, count) => {
    const start1 = from || 1;
    const end1 = start1 + (count || source.text.length);
    const segments = [
      { Start: 1, Length: 46 },
      { Start: 47, Length: 40 },
      { Start: 87, Length: source.text.length - 86 }
    ].filter(seg => seg.Start + seg.Length > start1 && seg.Start < end1);
    return { Count: segments.length, Item: idx => segments[idx - 1] };
  };
  const origDesc = Object.getOwnPropertyDescriptor(source.TextFrame, 'TextRange');
  Object.defineProperty(source.TextFrame, 'TextRange', {
    get() {
      const tr = origDesc.get.call(source.TextFrame);
      const origTrChars = tr.Characters.bind(tr);
      tr.Characters = (from, count) => {
        charCallCount++;
        return origTrChars(from, count);
      };
      tr.Runs = full.Runs;
      return tr;
    }
  });

  const origCapture = controller.captureSlideFont;
  let fontCaptures = 0;
  controller.captureSlideFont = (...args) => {
    fontCaptures++;
    return origCapture(...args);
  };

  const replacer = controller.spanReplacer(full, 6, longLatex);
  assert.equal(fontCaptures, 3, '3 uniform formatting runs across 122 chars should only capture 3 font snapshots');
  assert.ok(charCallCount <= 10, 'expected bounded run calls, got ' + charCallCount);

  env.faults.failNext('text.Delete', 'after');
  const context = { slide: host.main, sourceShape: source,
    removeSpan: replacer.removeSpan, restoreSpan: replacer.restoreSpan };
  assert.equal(controller.HandleSessionResult({ ...MATHTYPE_READY }, context), false);
  assert.equal(source.text, 'Intro ' + longLatex + ' tail');
  assert.deepEqual(source.fonts, originalFonts);

  // Also verify retainSlideRecovery omits per-character/run font arrays.
  controller.retainSlideRecovery({ sourceSnapshot: { id: 1, type: 17, text: 'a', metadata: '{}' },
    recoverySnapshot: replacer.recoverySnapshot }, 'Shape 1', 'boom');
  assert.equal(controller.g_slideRecoveryRequired.source.fonts, undefined);
  assert.equal(controller.g_slideRecoveryRequired.source.runs, undefined);
  assert.equal(controller.g_slideRecoveryRequired.source.raw, longLatex);
});

test('S2_CO02: linked picture with Type 13 and LinkFormat.SourceFullName is declined before tag lookup', async () => {
  const { c: controller, env, host, source } = pictureFixture();
  source.Type = 13;
  source.LinkFormat = { SourceFullName: 'C:\\fixtures\\ordinary_pic.png' };
  host.selection = host.shapeSelection([source]);

  assert.equal(controller.isGroupedOrLinkedShape(source), true);
  controller.ToggleLatex();
  await settle(env);
  assert.deepEqual(host.main.list, [source]);
  assert.equal(controller.g_lastToggleSummary.converted, 0);
  assert.equal(controller.g_lastToggleSummary.skipped, 1);
  assert.ok(env.alerts.some(msg => /Grouped or linked targets cannot be replaced safely/i.test(msg)));

  env.alerts.length = 0;
  controller.EditEquation();
  await settle(env);
  assert.deepEqual(host.main.list, [source]);
  assert.ok(env.alerts.some(msg => /Grouped or linked targets cannot be replaced safely/i.test(msg)));
});

test('S2_CO02: single-line LaTeX span inside a multiline bulleted textbox is declined before deletion', () => {
  const { c: controller, host } = setup();
  const bulleted = host.addShape(host.main, 'textbox', 40, 40, 260, 80);
  bulleted.text = 'Item 1 $u_1$\rItem 2 $u_2$';
  const full = bulleted.TextFrame.TextRange;
  full.Characters(8, 1).ParagraphFormat.Bullet.Type = 1;
  assert.throws(
    () => controller.spanReplacer(full, 7, '$u_1$'),
    /Multiline bulleted text cannot be recovered safely/
  );
  assert.equal(bulleted.text, 'Item 1 $u_1$\rItem 2 $u_2$');
});

test('Toggle summaries retain logs and state while complete conversions stay silent', async () => {
  const { c: controller, env } = setup({ bridgeNotices: true });
  const logs = [];
  controller.wpsLog = message => logs.push(message);
  const summary = { found: 2, converted: 2, skipped: 0, errors: [] };
  controller.reportSummary(summary);
  await settle(env);
  assert.equal(controller.g_lastToggleSummary, summary);
  assert.deepEqual(logs, ['Toggle LaTeX: found 2, converted 2, skipped 0']);
  assert.deepEqual(env.alerts, []);
  assert.deepEqual(env.requests, []);
});

test('Toggle summary notices select canonical codes, counts, and at most three errors', async () => {
  for (const [flags, converted, code, level, message] of [
    [{}, 1, 'toggle_partial', 'warning', 'Toggle LaTeX completed with skipped items or errors.'],
    [{}, 0, 'toggle_failed', 'error', 'Toggle LaTeX could not convert any formulas.'],
    [{ recoveryRequired: true }, 0, 'toggle_recovery_stopped', 'error', 'Toggle LaTeX stopped because the slide changed or host recovery was required.'],
    [{ sourceConflict: true }, 1, 'toggle_recovery_stopped', 'error', 'Toggle LaTeX stopped because the slide changed or host recovery was required.']
  ]) {
    const { c: controller, env } = setup({ bridgeNotices: true });
    const summary = { found: 2, converted, skipped: 1, errors: ['first', 'second', 'third', 'fourth'], ...flags };
    controller.reportSummary(summary);
    await settle(env);
    const request = env.requests.find(item => item.url.endsWith('/dialog/notify'));
    assert.equal(request.body.code, code);
    assert.equal(request.body.level, level);
    assert.equal(request.body.message, message);
    assert.equal(request.body.detail, 'first\nsecond\nthird');
    assert.deepEqual(JSON.parse(JSON.stringify(request.body.stats)), { found: 2, converted, skipped: summary.skipped });
    assert.equal(env.alerts[0], message + '\n\nFound: 2\nConverted: ' + converted + '\nSkipped / Errors: ' + summary.skipped + '\n\nfirst\nsecond\nthird');
  }
});
