// Retain the source story when reconstructing host ranges from offsets.

function sourceDocument(doc) {
  return doc && doc.eqntideDocument ? doc.eqntideDocument : doc;
}

function sameSourceStory(left, right) {
  if (!left || !right) return false;
  try {
    if (typeof left.InStory === "function") return !!left.InStory(right);
    if (typeof right.InStory === "function") return !!right.InStory(left);
    if (typeof left.StoryType === "number" && typeof right.StoryType === "number") {
      // A story type identifies an instance only for the main document story.
      return left.StoryType === 1 && right.StoryType === 1;
    }
    return false;
  } catch (_) { return false; }
}

function duplicateSourceRange(range) {
  if (!range) return null;
  var source = range.Range || range;
  var duplicate = source.Duplicate;
  if (duplicate && typeof duplicate.SetRange === "function") return duplicate;
  return source;
}

function rangeInSourceStory(doc, source, start, end) {
  if (doc && doc.eqntideStoryRange) {
    if (source && !sameSourceStory(doc.eqntideStoryRange, source)) {
      throw new Error("The target belongs to a different story.");
    }
    return doc.Range(start, end);
  }
  var range = source && source.Duplicate;
  if (range && typeof range.SetRange === "function") {
    range.SetRange(start, end);
    if (!sameSourceStory(source, range)) {
      throw new Error("The source story is no longer available.");
    }
    return range;
  }
  if (!source || source.StoryType !== 1) {
    throw new Error("This host cannot retain the selected story safely.");
  }
  return doc.Range(start, end);
}

/** Expose document-style operations over one verified non-main story. */
function documentForSourceStory(doc, source) {
  if (!doc || !source) return doc;
  if (doc.eqntideStoryRange) {
    if (!sameSourceStory(doc.eqntideStoryRange, source)) {
      throw new Error("The target belongs to a different story.");
    }
    return doc;
  }
  if (source.StoryType === 1) return doc;
  var story = source.Duplicate;
  if (!story || typeof story.SetRange !== "function" || typeof story.WholeStory !== "function" ||
      typeof source.InStory !== "function") {
    throw new Error("This host cannot retain the selected story safely.");
  }
  story.WholeStory();
  if (!source.InStory(story)) throw new Error("The source story is no longer available.");
  var scoped = {
    eqntideDocument: doc,
    eqntideStoryRange: story,
    Range: function (start, end) {
      var range = story.Duplicate;
      range.WholeStory();
      if (typeof start === "number") range.SetRange(start, typeof end === "number" ? end : range.End);
      if (!story.InStory(range)) throw new Error("The source story is no longer available.");
      return range;
    }
  };
  ["FullName", "Name", "ActiveWindow"].forEach(function (name) {
    Object.defineProperty(scoped, name, { get: function () { return doc[name]; } });
  });
  Object.defineProperty(scoped, "Content", { get: function () { return scoped.Range(); } });
  ["Fields", "InlineShapes", "OMaths"].forEach(function (name) {
    Object.defineProperty(scoped, name, { get: function () { return scoped.Range()[name]; } });
  });
  return scoped;
}

EqnTideModules.register("story", "document");
