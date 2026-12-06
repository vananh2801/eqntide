// Non-native probes for explicitly deferred metadata and request-byte follow-ups.
const { setup, tagEquation } = require('./test_wps_slides');
const { c: controller, host } = setup();
const shape = host.addShape(host.main, 'picture', 0, 0, 50, 30);
const latex = String.raw`\frac{a}{B}`;
tagEquation(host, shape, { mode: 'mathtype', mathml: '<math><mi>a</mi></math>', latex });
const readOriginal = shape.Tags.Item;
shape.Tags.Item = name => readOriginal(name).toUpperCase();
const uppercasedTags = controller.readMeta(shape).latex;
shape.Tags = null;
const alternativeOnly = controller.readMeta(shape).latex;
const unicode = { id: 'unicode', data: '\u6f22'.repeat(200), from: 'latex', to: 'picture', font_pt: 18 };
const estimatedBytes = controller.estimateSnippetItemBytes(unicode);
const actualBytes = Buffer.byteLength(JSON.stringify(unicode), 'utf8');
const oversized = { ...unicode, id: 'oversized', data: 'x'.repeat(controller.MAX_BATCH_CHUNK_BYTES + 1) };
const chunks = controller.buildSnippetChunks([oversized]);
console.log(JSON.stringify({ verification: 'Mock only; native hosts untested',
  FU01: { source: latex, uppercasedTags, alternativeOnly, casePreservedWithTags: uppercasedTags === latex },
  FU02: { estimatedBytes, actualBytes, byteEstimateExact: estimatedBytes === actualBytes,
    oversizedChunks: chunks.length, oversizedItemBytes: Buffer.byteLength(JSON.stringify(chunks[0][0].payload), 'utf8'),
    chunkLimit: controller.MAX_BATCH_CHUNK_BYTES } }, null, 2));
