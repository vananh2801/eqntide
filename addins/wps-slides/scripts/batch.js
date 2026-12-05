// wps-slides: batch responsibilities.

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
function convertSnippetsChunked(actionId, operation, items, onChunk, onDone) {
  var chunks = buildSnippetChunks(items);
  var chunkIndex = 0;
  function nextChunk() {
    if (chunkIndex >= chunks.length) {
      onDone();
      return;
    }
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
        var json = parseJsonSafe(responseText);
        if (status === 200 && json && Array.isArray(json.results)) {
          var byId = Object.create(null);
          for (var j = 0; j < json.results.length; j++) {
            var res = json.results[j];
            if (res && res.id !== undefined) byId[String(res.id)] = res;
          }
          onChunk(chunk, byId, null);
        } else {
          var errMsg = (json && json.error) || responseText || ("HTTP " + status);
          onChunk(chunk, null, { status: status, message: errMsg });
        }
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
