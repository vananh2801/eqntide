const assert = require('node:assert/strict');
const { test } = require('node:test');
const { writerHost, writerController, collection, equationXml } = require('./helpers/writer_host');

test('ST01/ST02: equal story offsets never share text or font storage', () => {
  const host = writerHost({ body: { text: 'BODY\r', type: 1 },
    header: { text: 'HEAD\r', type: 7 }, secondHeader: { text: 'NEXT\r', type: 7 },
    footer: { text: 'FOOT\r', type: 9 }, footnote: { text: 'NOTE\r', type: 2 },
    textFrame: { text: 'TEXT\r', type: 5 } });
  const bodyBefore = host.stories.get('body').snapshot();
  const header = host.stories.get('header').range(0, 4);
  const secondHeader = host.stories.get('secondHeader').range(0, 4);
  assert.equal(header.InStory(header.Duplicate), true);
  assert.equal(header.InStory(secondHeader), false);
  header.Text = 'EDIT';
  header.Font.Size = 72;
  assert.deepEqual(host.stories.get('body').snapshot(), bodyBefore);
  assert.equal(secondHeader.Text, 'NEXT');
  assert.equal(secondHeader.Font.Size, 12);
  assert.equal(host.doc.Range(0, 4).Text, 'BODY', 'Document.Range always addresses the body in this mock');
});

test('ST03/ST04: duplicated ranges retain the owning story after SetRange', () => {
  const host = writerHost({ body: { text: 'body\r', type: 1 },
    note: { text: 'left equation right\r', type: 2 } });
  const source = host.stories.get('note').range(5, 13);
  const duplicate = source.Duplicate;
  duplicate.SetRange(0, 4);
  assert.equal(duplicate.Text, 'left');
  assert.equal(source.Text, 'equation');
  assert.equal(duplicate.InStory(source), true);
  assert.equal(duplicate.InStory(host.doc.Content), false);
  assert.throws(() => duplicate.SetRange(0, 100), /out of bounds/);
});

test('CO04: fixture fonts and ranges use UTF-16 offsets', () => {
  const host = writerHost({ body: { text: 'A\u{1f600}B\r', type: 1 } });
  const story = host.stories.get('body');
  assert.equal(story.fonts.length, story.text.length);
  assert.equal(story.range(1, 3).Text, '\u{1f600}');
  story.range(3, 4).Font.Size = 72;
  assert.equal(story.fonts[3].Size, 72);
  assert.equal(story.fonts[2].Size, 12);
});

for (const [name, type] of [['header', 7], ['footer', 9], ['footnote', 2],
  ['endnote', 3], ['textFrame', 5]]) {
  test(`ST01/ST03: ${name} replacement leaves matching body offsets untouched`, () => {
    const host = writerHost({ body: { text: 'BODYTEXT\r', type: 1 },
      [name]: { text: 'A \u0001 B\r', type } });
    const story = host.stories.get(name);
    story.addEquation(2);
    const source = story.range(2, 3);
    host.select(source);
    const { context } = writerController(host);
    const targets = context.findAllEquationTargetsInRange(source, host.doc);
    assert.equal(targets.length, 1);
    const bodyBefore = host.stories.get('body').snapshot();
    context.replaceEquationWithLatex(host.doc, 2, 3, '$x$', false, targets[0].sourceRange);
    assert.equal(story.text, 'A $x$ B\r');
    assert.deepEqual(host.stories.get('body').snapshot(), bodyBefore);
  });
}

test('ST02: fallback collections cannot substitute another header of the same type', () => {
  const host = writerHost({ body: { text: 'BODY\r', type: 1 },
    header: { text: 'A \u0001 B\r', type: 7 }, secondHeader: { text: 'C \u0001 D\r', type: 7 } });
  const original = host.stories.get('header').range(2, 3);
  const foreign = host.stories.get('secondHeader').addEquation(2);
  host.app.Selection = { Range: original, InlineShapes: collection([foreign]) };
  const { context } = writerController(host);
  assert.equal(context.findAllEquationTargetsInRange(original, host.doc).length, 0);
  const scoped = context.documentForSourceStory(host.doc, original);
  assert.throws(() => context.documentForSourceStory(scoped, foreign.Range), /different story/);
});

test('ST04: unsupported non-main ranges are rejected before body access', () => {
  const host = writerHost();
  const { context } = writerController(host);
  let bodyAccesses = 0;
  const doc = { Range() { bodyAccesses++; throw Error('Unexpected body fallback'); } };
  assert.throws(() => context.documentForSourceStory(doc, { StoryType: 7, Start: 0, End: 1 }), /safely/);
  assert.throws(() => context.rangeInSourceStory(doc, { StoryType: 7 }, 0, 1), /safely/);
  assert.throws(() => context.documentForSourceStory(doc, { Start: 0, End: 1 }), /safely/);
  assert.throws(() => context.rangeInSourceStory(doc, {}, 0, 1), /safely/);
  assert.equal(context.sameSourceStory({}, {}), false);
  assert.equal(bodyAccesses, 0);
});

test('ST02/ST04: a verified story handle remains safe when StoryType is missing', () => {
  const host = writerHost({ body: { text: 'BODY\r', type: 1 },
    header: { text: 'A \u0001 B\r', type: 7 }, secondHeader: { text: 'C \u0001 D\r', type: 7 } });
  const source = host.stories.get('header').range(2, 3);
  delete source.StoryType;
  const foreign = host.stories.get('secondHeader').addEquation(2);
  host.app.Selection = { Range: source, InlineShapes: collection([foreign]) };
  const { context } = writerController(host);
  const scoped = context.documentForSourceStory(host.doc, source);
  assert.equal(scoped.Range(0, 1).Text, 'A');
  assert.equal(context.findAllEquationTargetsInRange(source, host.doc).length, 0);
  assert.throws(() => context.rangeInSourceStory(host.doc,
    { StoryType: 7, Duplicate: { StoryType: 7, SetRange() {} } }, 0, 1), /no longer available/);
});

test('ST05: field discovery retains the complete non-main EMBED span', () => {
  const instruction = ' EMBED Equation.DSMT4 ';
  const fieldText = '\u0013' + instruction + '\u0014\u0001\u0015';
  const host = writerHost({ body: { text: 'BODY CONTENT THAT MUST STAY\r', type: 1 },
    header: { text: fieldText + '\u200c\r', type: 7 } });
  const story = host.stories.get('header');
  story.addEquation(0, fieldText.length);
  const source = story.range(0, fieldText.length);
  source.Fields = collection([{ Code: story.range(1, 1 + instruction.length),
    Result: story.range(2 + instruction.length, 3 + instruction.length) }]);
  host.select(source);
  const { context } = writerController(host);
  const targets = context.findMathTypeFieldTargetsInRange(source, host.doc);
  assert.deepEqual(Array.from(targets, item => [item.start, item.end]), [[0, fieldText.length]]);
  assert.equal(targets[0].sourceRange.InStory(source), true);
});

test('ST03/ST05: MathType import and continuation use the source story', () => {
  const host = writerHost({ body: { text: 'BODYTEXT\r', type: 1 },
    header: { text: 'A $x$ B\r', type: 7 } });
  const story = host.stories.get('header');
  story.range(0, 2).Font.Size = 72;
  const source = story.range(2, 5);
  host.select(source);
  const { context } = writerController(host);
  const bodyBefore = host.stories.get('body').snapshot();
  const scoped = context.documentForSourceStory(host.doc, source);
  assert.equal(context.getDocEnd(scoped), story.text.length);
  assert.equal(context.continuationFontForRange(source, true).Size, 72);
  assert.ok(context.insertMathTypeAtDocRange(host.doc, source, { flat_opc: equationXml }, false));
  assert.equal(story.text, 'A \u0001 B\r');
  assert.deepEqual(host.stories.get('body').snapshot(), bodyBefore);
});

test('ST01/ST05: a two-formula header batch uses story-local lengths and reverse offsets', () => {
  const host = writerHost({ body: { text: 'BODY CONTENT MUST STAY EXACTLY THE SAME\r', type: 1 },
    header: { text: '$x$ and $y$\r', type: 7 } });
  const story = host.stories.get('header');
  const source = story.range(0, 11);
  host.select(source);
  const { context, alerts } = writerController(host, { navigator: { platform: 'Win32' } });
  const bodyBefore = host.stories.get('body').snapshot();
  context.ajaxPost = (url, payload, callback) => {
    const request = JSON.parse(payload);
    assert.ok(url.endsWith('/convert/snippets'));
    callback(200, JSON.stringify({ results: request.items.map(item => ({
      id: item.id, ok: true, status: 200, result: equationXml
    })) }));
  };
  context.batchLatexToMathType(host.doc, host.app.Selection,
    [{ start: 0, end: 3, raw: '$x$', latex: 'x' }, { start: 8, end: 11, raw: '$y$', latex: 'y' }],
    { start: 0, end: 11, sourceRange: source, fontPt: 12 });
  assert.equal(story.text, '\u0001 and \u0001\r');
  assert.deepEqual(host.stories.get('body').snapshot(), bodyBefore);
  assert.deepEqual(alerts, []);
  assert.equal(context.g_latexBatchActive, false);
});

test('ST01/ST03: non-zero header story offsets (WPS global coordinates) clamp prefix bounds to story start', () => {
  const host = writerHost({ body: { text: 'BODY_STORY\r', type: 1 },
    header: { text: 'HDR1_SENTINEL $h_1$\r', type: 7 } });
  const headerStory = host.stories.get('header');
  const baseOffset = 119;
  function makeGlobalRange(globalStart, globalEnd) {
    let startPos = globalStart;
    let endPos = globalEnd;
    let inHeader = startPos >= baseOffset && endPos <= baseOffset + headerStory.text.length;
    const rangeObj = {
      Document: host.doc,
      StoryType: 7,
      get Start() { return startPos; },
      get End() { return endPos; },
      get Text() {
        if (!inHeader) return 'CROSSED_INTO_BODY';
        return headerStory.text.slice(startPos - baseOffset, endPos - baseOffset);
      },
      get WordOpenXML() {
        return headerStory.range(startPos - baseOffset, endPos - baseOffset).WordOpenXML;
      },
      get Font() {
        return headerStory.range(startPos - baseOffset, endPos - baseOffset).Font;
      },
      get Duplicate() { return makeGlobalRange(startPos, endPos); },
      WholeStory() {
        startPos = baseOffset;
        endPos = baseOffset + headerStory.text.length;
        inHeader = true;
      },
      SetRange(nextStart, nextEnd) {
        startPos = nextStart;
        endPos = nextEnd;
        inHeader = nextStart >= baseOffset && nextEnd <= baseOffset + headerStory.text.length;
      },
      InStory(other) {
        return inHeader && !!other && other.StoryType === 7 && other.Start >= baseOffset;
      }
    };
    return rangeObj;
  }
  const { context } = writerController(host);
  const fullHeader = makeGlobalRange(baseOffset, baseOffset + headerStory.text.length);
  const scoped = context.documentForSourceStory(host.doc, fullHeader);
  assert.equal(context.getDocStart(scoped), baseOffset);
  assert.equal(context.getDocEnd(scoped), baseOffset + headerStory.text.length);

  const sourceSnap = context.captureWriterSource(fullHeader, host.doc);
  assert.equal(sourceSnap.prefix, '');
  assert.equal(sourceSnap.text, 'HDR1_SENTINEL $h_1$\r');
  assert.ok(context.validateWriterSource(sourceSnap, host.doc));

  const formulaRange = makeGlobalRange(baseOffset + 14, baseOffset + 19);
  const mutationSnap = context.captureWriterMutation(scoped, formulaRange);
  assert.equal(mutationSnap.prefix, 'HDR1_SENTINEL ');
  assert.equal(mutationSnap.text, '$h_1$');
  assert.equal(mutationSnap.suffix, '\r');
});
