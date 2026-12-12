// wps-slides: batch responsibilities.

function strictBatchResults(expectedIds, results) {
  var expected = Object.create(null);
  var mapped = Object.create(null);
  expectedIds.forEach(function (identifier) {
    if (typeof identifier !== "string" || expected[identifier]) throw new Error("Duplicate or invalid requested batch ID.");
    expected[identifier] = true;
  });
  if (!Array.isArray(results) || results.length !== expectedIds.length) throw new Error("Missing batch result IDs.");
  results.forEach(function (result) {
    if (!result || typeof result.id !== "string" || !expected[result.id] || mapped[result.id]) {
      throw new Error("Duplicate, unexpected or invalid batch result ID.");
    }
    mapped[result.id] = result;
  });
  return mapped;
}

function cleanupBatchResultFiles(results) {
  if (!Array.isArray(results)) return;
  var paths = [];
  for (var i = 0; i < results.length; i++) {
    var entry = results[i];
    if (!entry) continue;
    if (entry.emf_path) paths.push(entry.emf_path);
    if (entry.png_path) paths.push(entry.png_path);
    if (entry.pptx_path) paths.push(entry.pptx_path);
  }
  if (paths.length > 0) cleanupTempFiles(paths);
}

function buildSnippetChunks(items) {
  var chunks = [];
  var current = [];
  var currentBytes = 128;
  for (var i = 0; i < items.length; i++) {
    var item = items[i];
    var payload = {
      id: String(item.id !== undefined ? item.id : i),
      data: item.data,
      from: item.from || "auto",
      to: item.to || "picture",
      font_pt: typeof item.font_pt === "number" ? item.font_pt : DEFAULT_SLIDE_FONT_PT
    };
    var itemBytes = estimateSnippetItemBytes(payload);
    if (current.length > 0 &&
        (current.length >= MAX_BATCH_CHUNK_ITEMS || currentBytes + itemBytes > MAX_BATCH_CHUNK_BYTES)) {
      chunks.push(current);
      current = [];
      currentBytes = 128;
    }
    current.push({ item: item, payload: payload });
    currentBytes += itemBytes;
  }
  if (current.length > 0) chunks.push(current);
  return chunks;
}

/** Dispatch size-bounded chunks to POST /convert/snippets with UI yields between chunks. */
function convertSnippetsChunked(actionId, operation, items, onChunk, onDone, action) {
  var context = action || g_currentAction;
  var chunks = buildSnippetChunks(items);
  var chunkIndex = 0;
  function releaseChunk(chunk) {
    if (!chunk) return;
    for (var idx = 0; idx < chunk.length; idx++) {
      if (!chunk[idx]) continue;
      chunk[idx].item = null;
      if (chunk[idx].payload) {
        chunk[idx].payload.data = null;
        chunk[idx].payload = null;
      }
      chunk[idx] = null;
    }
  }
  function releaseAllChunks() {
    for (var chIdx = 0; chIdx < chunks.length; chIdx++) {
      releaseChunk(chunks[chIdx]);
      chunks[chIdx] = null;
    }
    chunks.length = 0;
  }
  function nextChunk() {
    if (context && !actionIsCurrent(context)) { releaseAllChunks(); onDone(); return; }
    if (chunkIndex >= chunks.length) {
      releaseAllChunks();
      onDone();
      return;
    }
    var activeIndex = chunkIndex;
    var chunk = chunks[chunkIndex++];
    var payloadItems = [];
    for (var i = 0; i < chunk.length; i++) {
      payloadItems.push(chunk[i].payload);
    }
    ajaxPost(
      BRIDGE_URL + "/convert/snippets",
      JSON.stringify({
        action_id: actionId,
        source_app: SOURCE_APP,
        operation: operation,
        items: payloadItems
      }),
      function (status, responseText) {
        payloadItems.length = 0;
        var json = parseJsonSafe(responseText);
        if (context && !actionIsCurrent(context)) {
          if (json && Array.isArray(json.results)) cleanupBatchResultFiles(json.results);
          releaseAllChunks();
          onDone();
          return;
        }
        if (status === 200 && json && Array.isArray(json.results)) {
          var byId;
          try { byId = strictBatchResults(chunk.map(function (entry) { return entry.payload.id; }), json.results); }
          catch (error) {
            cleanupBatchResultFiles(json.results);
            onChunk(chunk, null, { status: 200, message: error.message, strictError: true });
            releaseAllChunks();
            onDone();
            return;
          }
          if (onChunk(chunk, byId, null) === false) {
            cleanupBatchResultFiles(json.results);
            releaseAllChunks();
            onDone();
            return;
          }
        } else {
          var errMsg = (json && json.error) || responseText || ("HTTP " + status);
          if (onChunk(chunk, null, { status: status, message: errMsg }) === false) {
            releaseAllChunks();
            onDone();
            return;
          }
        }
        releaseChunk(chunk);
        chunks[activeIndex] = null;
        if (chunkIndex < chunks.length && typeof setTimeout === "function") {
          setTimeout(nextChunk, 0);
        } else {
          nextChunk();
        }
      },
      60000
    );
  }
  nextChunk();
}

/** Run `worker(item, index, next)` with bounded concurrency, then `done()`. */
function runWithConcurrency(items, maxConcurrency, worker, done) {
  if (!items || items.length === 0) {
    done();
    return;
  }
  var limit = Math.max(1, maxConcurrency || 1);
  var nextIndex = 0;
  var inFlight = 0;
  var finished = false;
  var pumping = false;

  function pump() {
    if (pumping || finished) return;
    pumping = true;
    try {
      while (inFlight < limit && nextIndex < items.length) {
        var idx = nextIndex++;
        inFlight++;
        (function (itemIndex) {
          var completed = false;
          worker(items[itemIndex], itemIndex, function () {
            if (completed) return;
            completed = true;
            inFlight--;
            if (nextIndex >= items.length && inFlight === 0) {
              if (!finished) {
                finished = true;
                done();
              }
              return;
            }
            pump();
          });
        })(idx);
      }
      if (nextIndex >= items.length && inFlight === 0 && !finished) {
        finished = true;
        done();
      }
    } finally {
      pumping = false;
    }
  }

  pump();
}


EqnTideModules.register("batch", "latex");
