// Stage and verify a replacement before removing its source.

var g_slideRecoveryRequired = null;
var g_slideRecoveryTimer = null;

function sameSlideOwner(left, right) {
  if (!left || !right || Number(left.SlideID) !== Number(right.SlideID)) return false;
  if (left === right) return true;
  if (!left.Parent || !right.Parent) return false;
  if (left.Parent === right.Parent) return true;
  try {
    var leftWindow = readPresentationWindowId(left.Parent);
    var rightWindow = readPresentationWindowId(right.Parent);
    if (leftWindow || rightWindow) return !!leftWindow && leftWindow === rightWindow;
    var leftIdentity = readPresentationIdentity(left.Parent);
    var rightIdentity = readPresentationIdentity(right.Parent);
    return !!leftIdentity && leftIdentity === rightIdentity;
  } catch (_) { return false; }
}

function slideSourceMetadata(shape) {
  var alt = "";
  try { alt = String(shape.AlternativeText || ""); } catch (_) {}
  return JSON.stringify([alt, readTag(shape, "EQNTIDE_MODE"),
    readTag(shape, "EQNTIDE_MATHML"), readTag(shape, "EQNTIDE_LATEX"),
    readTag(shape, "EQNTIDE_FONT_PT"), readTag(shape, "EQNTIDE_DEPTH_PT")]);
}

function isGroupedOrLinkedShape(shape) {
  if (!shape) return true;
  try {
    if (shape.Child === -1 || shape.Child === true) return true;
    var type = Number(shape.Type);
    if (type === 6 || type === 10 || type === 11 || type === 28 || type === 29) return true;
  } catch (_) {}
  try {
    var link = shape.LinkFormat;
    if (link) {
      var sourceName = "";
      try { sourceName = String(link.SourceFullName || "").trim(); } catch (_) {}
      if (sourceName.length > 0) return true;
    }
  } catch (_) {}
  return false;
}

function captureSlideSource(shape) {
  var slide = shapeSlide(shape);
  if (!slide) {
    if (isGroupedOrLinkedShape(shape)) throw new Error("Grouped or linked targets cannot be replaced safely.");
    throw new Error("Source conflict: the original slide is unavailable.");
  }
  return { shape: shape, slide: slide, id: Number(shape.Id), type: Number(shape.Type),
    text: shapeText(shape), metadata: slideSourceMetadata(shape), meta: readMeta(shape), tikzTag: readTikzTag(shape) };
}

function validateSlideSource(snapshot) {
  var valid = false;
  try {
    valid = !!snapshot && sameSlideOwner(shapeSlide(snapshot.shape), snapshot.slide) &&
      shapeIsAt(snapshot.slide, snapshot.shape, Number(snapshot.shape.ZOrderPosition)) &&
      Number(snapshot.shape.Id) === snapshot.id && Number(snapshot.shape.Type) === snapshot.type &&
      shapeText(snapshot.shape) === snapshot.text && slideSourceMetadata(snapshot.shape) === snapshot.metadata;
  } catch (_) {}
  if (!valid) {
    var error = new Error("Source conflict: the original shape or text changed. Run the command again on the intended source.");
    error.eqntideSourceConflict = true;
    throw error;
  }
}

function retainSlideRecovery(ctx, target, message) {
  if (g_slideRecoveryTimer !== null) clearTimeout(g_slideRecoveryTimer);
  var source = ctx.sourceSnapshot;
  var detached = source ? { id: source.id, type: source.type, text: source.text, metadata: source.metadata } : null;
  var compactRecovery = null;
  if (ctx.recoverySnapshot) {
    compactRecovery = {
      start: ctx.recoverySnapshot.start,
      text: ctx.recoverySnapshot.text,
      raw: ctx.recoverySnapshot.raw
    };
  }
  g_slideRecoveryRequired = { target: target, message: message,
    source: compactRecovery || detached, expiresAt: Date.now() + 15 * 60 * 1000 };
  g_slideRecoveryTimer = setTimeout(function () {
    g_slideRecoveryRequired = null;
    g_slideRecoveryTimer = null;
  }, 15 * 60 * 1000);
}

function slideRecoveryError(message) {
  var error = new Error(message);
  error.eqntideRecoveryRequired = true;
  return error;
}

function readShapeAt(slide, position) {
  if (position < 1 || position > Number(slide.Shapes.Count)) return null;
  return slide.Shapes.Item(position);
}

function shapeIsAt(slide, shape, position) {
  var current = readShapeAt(slide, position);
  return !!current && Number(current.Id) === Number(shape.Id);
}

function hasNonEmptyActionField(owner, property) {
  try {
    var value = owner && owner[property];
    return typeof value === "string" && value.length > 0;
  } catch (_) {
    return true;
  }
}

function isNoneSlideAction(action) {
  if (!action) return false;
  var actionCode = Number(action.Action);
  if (actionCode === 0) return true;
  // WPS Presentation on Linux reports -1 for unset ActionSettings alongside
  // empty hyperlink/run/slideshow fields and no sound or animation trigger.
  if (actionCode !== -1) return false;
  var hyperlink = null;
  try { hyperlink = action.Hyperlink; } catch (_) { return false; }
  if (hyperlink && (hasNonEmptyActionField(hyperlink, "Address") || hasNonEmptyActionField(hyperlink, "SubAddress"))) {
    return false;
  }
  if (hasNonEmptyActionField(action, "Run") || hasNonEmptyActionField(action, "SlideShowName") ||
      hasNonEmptyActionField(action, "ActionVerb")) {
    return false;
  }
  try {
    if (action.AnimateAction && Number(action.AnimateAction) !== 0) return false;
  } catch (_) {
    return false;
  }
  return true;
}

function requireNoSlideActions(owner) {
  var settings = owner && owner.ActionSettings;
  if (!settings || typeof settings.Item !== "function") throw new Error("The host cannot verify this target's interactive behavior safely.");
  for (var index = 1; index <= 2; index++) {
    var action = settings.Item(index);
    if (!action || !isNoneSlideAction(action) || !action.SoundEffect || Number(action.SoundEffect.Type) !== 0) {
      throw new Error("Targets with hyperlinks or slide-show actions cannot be replaced safely.");
    }
  }
}

function requireReplaceableSlideShape(slide, shape) {
  if (!shape || !shape.Parent || !shape.Parent.Shapes || isGroupedOrLinkedShape(shape)) {
    throw new Error("Grouped or linked targets cannot be replaced safely.");
  }
  if (!sameSlideOwner(slide, shape.Parent)) throw new Error("Source conflict: the shape belongs to another slide.");
  if (!isFinite(shape.Id) || !isFinite(shape.ZOrderPosition) || !shapeIsAt(slide, shape, shape.ZOrderPosition)) {
    throw new Error("The source shape is no longer available.");
  }
  requireNoSlideActions(shape);
  if (shape.HasTextFrame) requireNoSlideActions(shape.TextFrame.TextRange);
  var timeline = slide.TimeLine;
  if (!timeline || !timeline.MainSequence || !timeline.InteractiveSequences) {
    throw new Error("The host cannot verify this target's animations safely.");
  }
  if (!isFinite(timeline.MainSequence.Count) || !isFinite(timeline.InteractiveSequences.Count)) {
    throw new Error("The host cannot verify this target's animation sequences safely.");
  }
  function checkSequence(sequence) {
    if (!sequence || !isFinite(sequence.Count)) throw new Error("The host cannot verify this target's animation sequences safely.");
    for (var index = 1; index <= Number(sequence.Count); index++) {
      var effect = sequence.Item(index);
      var target = effect && effect.Shape;
      if (!target || !isFinite(target.Id)) throw new Error("An animation target cannot be verified.");
      if (Number(target.Id) === Number(shape.Id)) throw new Error("Animated targets cannot be replaced safely.");
      var trigger = null;
      try { trigger = effect && effect.Timing && effect.Timing.TriggerShape; } catch (_) {}
      if (trigger && isFinite(trigger.Id) && Number(trigger.Id) === Number(shape.Id)) {
        throw new Error("Animated targets cannot be replaced safely.");
      }
    }
  }
  checkSequence(timeline.MainSequence);
  for (var index = 1; index <= Number(timeline.InteractiveSequences.Count); index++) {
    checkSequence(timeline.InteractiveSequences.Item(index));
  }
}

function removeSlideStage(slide, shape) {
  var position = Number(shape.ZOrderPosition);
  if (!shapeIsAt(slide, shape, position)) throw slideRecoveryError("The staged replacement cannot be located for cleanup.");
  var count = Number(slide.Shapes.Count);
  try { shape.Delete(); } catch (_) {}
  if (Number(slide.Shapes.Count) !== count - 1) throw slideRecoveryError("The staged replacement could not be removed.");
}

function cleanPreparedSlideShapes(slide, originalCount) {
  var created = Number(slide.Shapes.Count) - originalCount;
  if (created < 0) throw slideRecoveryError("The slide changed during replacement preparation.");
  while (created-- > 0) removeSlideStage(slide, slide.Shapes.Item(slide.Shapes.Count));
}

function slideTriState(value, message) {
  if (value === true || (typeof value === "number" && (value === -1 || value === 1))) return -1;
  if (value === false || value === 0) return 0;
  throw new Error(message || "The host cannot verify this tri-state property safely.");
}

function slideFlipState(value) {
  return slideTriState(value, "The host cannot verify this shape's flip state safely.");
}

function angularDeltaDegrees(left, right) {
  var diff = ((Number(left) - Number(right)) % 360 + 540) % 360 - 180;
  return Math.abs(diff);
}

function prepareSlideLayer(slide, stage, source) {
  if (!source) return;
  if (typeof source.Rotation !== "number" || !isFinite(source.Rotation)) throw new Error("The source rotation cannot be verified.");
  var horizontal = slideFlipState(source.HorizontalFlip);
  var vertical = slideFlipState(source.VerticalFlip);
  stage.Rotation = 0;
  if (horizontal === -1) stage.Flip(0);
  if (vertical === -1) stage.Flip(1);
  stage.Rotation = source.Rotation;
  var desired = Number(source.ZOrderPosition) + 1;
  var remaining = Number(slide.Shapes.Count);
  while (Number(stage.ZOrderPosition) > desired && remaining-- > 0) stage.ZOrder(3);
  if (Number(stage.ZOrderPosition) !== desired || typeof stage.Rotation !== "number" || !isFinite(stage.Rotation) ||
      angularDeltaDegrees(stage.Rotation, source.Rotation) > 0.02 ||
      slideFlipState(stage.HorizontalFlip) !== horizontal || slideFlipState(stage.VerticalFlip) !== vertical) {
    throw new Error("The replacement's placement could not be verified.");
  }
}

function slideFormatSnapshot(owner, names) {
  var snapshot = {};
  for (var index = 0; index < names.length; index++) {
    var value = owner[names[index]];
    if (typeof value === "string" || typeof value === "boolean" || (typeof value === "number" && isFinite(value))) snapshot[names[index]] = value;
  }
  return snapshot;
}

function restoreSlideFormat(owner, snapshot) {
  Object.keys(snapshot).forEach(function (name) {
    if (owner[name] !== snapshot[name]) owner[name] = snapshot[name];
  });
}

function captureSlideFont(range, advancedRange) {
  var font = range.Font;
  var snapshot = slideFormatSnapshot(font, ["Name", "NameAscii", "NameComplexScript", "NameFarEast", "NameOther",
    "Size", "Bold", "Italic", "Underline", "Shadow", "Emboss", "BaselineOffset"]);
  if (typeof snapshot.Name !== "string" || !snapshot.Name || !isFinite(snapshot.Size) || snapshot.Size <= 0 || snapshot.Size === 9999999) {
    throw new Error("The host cannot capture this text's formatting safely.");
  }
  try {
    snapshot.Bold = slideTriState(snapshot.Bold);
    snapshot.Italic = slideTriState(snapshot.Italic);
  } catch (_) {
    throw new Error("The host cannot capture this text's formatting safely.");
  }
  var color = font.Color;
  if (!color || (Number(color.Type) !== 1 && Number(color.Type) !== 2)) {
    throw new Error("The host cannot capture this text's color safely.");
  }
  snapshot.color = slideFormatSnapshot(color, ["Type", "RGB", "SchemeColor", "ObjectThemeColor", "Brightness", "TintAndShade"]);
  if (advancedRange) {
    var advanced = advancedRange.Font;
    if (!advanced || !advanced.Fill || !advanced.Line || !advanced.Glow || !advanced.Reflection || !advanced.Shadow ||
        Number(advanced.Fill.Type) !== 1 || Number(advanced.Fill.Transparency) !== 0 ||
        Number(advanced.Line.Visible) !== 0 || Number(advanced.Glow.Radius) !== 0 ||
        Number(advanced.Reflection.Type) !== 0 || Number(advanced.Shadow.Visible) !== 0 ||
        Number(advanced.SoftEdgeFormat) !== 0 || Number(advanced.UnderlineStyle) !== 0) {
      throw new Error("Text effects or underline styles cannot be recovered safely; use plain text for this conversion.");
    }
    snapshot.advanced = slideFormatSnapshot(advanced, ["Allcaps", "Smallcaps", "Caps", "DoubleStrikeThrough",
      "Strike", "StrikeThrough", "Equalize", "Kerning", "Spacing", "Subscript", "Superscript"]);
    snapshot.language = slideFormatSnapshot(range, ["LanguageID", "IndentLevel"]);
  }
  return snapshot;
}

function restoreSlideFont(range, snapshot, advancedRange) {
  var values = {};
  Object.keys(snapshot).forEach(function (name) {
    if (name !== "color" && name !== "advanced" && name !== "language") values[name] = snapshot[name];
  });
  restoreSlideFormat(range.Font, values);
  var color = snapshot.color;
  var target = range.Font.Color;
  if (color.Type === 1) {
    if (typeof color.RGB === "number" && target.RGB !== color.RGB) target.RGB = color.RGB;
  } else {
    if (typeof color.ObjectThemeColor === "number" && color.ObjectThemeColor > 0) {
      if (target.ObjectThemeColor !== color.ObjectThemeColor) target.ObjectThemeColor = color.ObjectThemeColor;
    } else if (typeof color.SchemeColor === "number" && color.SchemeColor > 0) {
      if (target.SchemeColor !== color.SchemeColor) target.SchemeColor = color.SchemeColor;
    }
    ["Brightness", "TintAndShade"].forEach(function (name) {
      if (typeof color[name] === "number" && isFinite(color[name]) &&
          (typeof target[name] !== "number" || Math.abs(target[name] - color[name]) > 0.002)) {
        target[name] = color[name];
      }
    });
  }
  if (snapshot.advanced) restoreSlideFormat(advancedRange.Font, snapshot.advanced);
  if (snapshot.language) restoreSlideFormat(range, snapshot.language);
}

function slideColorMatches(actual, expected) {
  if (!actual || !expected || actual.Type !== expected.Type) return false;
  if (expected.Type === 1) return actual.RGB === expected.RGB;
  if (typeof expected.ObjectThemeColor === "number" && expected.ObjectThemeColor > 0) {
    if (actual.ObjectThemeColor !== expected.ObjectThemeColor) return false;
  } else if (typeof expected.SchemeColor === "number" && expected.SchemeColor > 0) {
    if (actual.SchemeColor !== expected.SchemeColor) return false;
  }
  var floats = ["Brightness", "TintAndShade"];
  for (var index = 0; index < floats.length; index++) {
    var name = floats[index];
    if (typeof expected[name] === "number") {
      if (typeof actual[name] !== "number" || Math.abs(actual[name] - expected[name]) > 0.002) return false;
    }
  }
  return true;
}

function slideFontMatches(actual, expected) {
  if (!actual || !expected) return false;
  var keys = Object.keys(expected);
  for (var index = 0; index < keys.length; index++) {
    var name = keys[index];
    if (name === "color") {
      if (!slideColorMatches(actual.color, expected.color)) return false;
    } else if (name === "advanced" || name === "language") {
      if (JSON.stringify(actual[name]) !== JSON.stringify(expected[name])) return false;
    } else if (actual[name] !== expected[name]) {
      return false;
    }
  }
  return true;
}

function withSlideMutation(ctx, prepare) {
  var slide = ctx.slide;
  if (!slide) throw new Error("The source slide is unavailable.");
  var source = ctx.replaceShape || ctx.sourceShape;
  var action = typeof ctx.generation === "number" ? ctx : ctx.actionContext;
  if (action && !actionIsCurrent(action)) throw new Error("Source conflict: the original presentation changed.");
  if (ctx.sourceSnapshot) validateSlideSource(ctx.sourceSnapshot);
  if (source) requireReplaceableSlideShape(slide, source);
  var originalCount = Number(slide.Shapes.Count);
  var sourcePosition = ctx.replaceShape ? Number(source.ZOrderPosition) : 0;
  var targetLabel = source ? ("Shape " + source.Id + " on slide " + slide.SlideID) : ("Slide " + slide.SlideID);
  var stage = null;
  var committed = false;
  var sourceMutationStarted = false;
  var previousMutating = g_slideMutating;
  var restoreSpan = ctx.restoreSpan;
  var removeSpan = ctx.removeSpan;
  g_slideMutating = true;
  ctx.mutationPhase = "prepared";
  try {
    stage = prepare();
    if (!stage || !isFinite(stage.Id) || Number(slide.Shapes.Count) !== originalCount + 1) {
      throw new Error("The host did not create one verified replacement.");
    }
    prepareSlideLayer(slide, stage, source);
    if (action && !actionIsCurrent(action)) throw new Error("Source conflict: the presentation changed before replacement.");
    if (ctx.sourceSnapshot) validateSlideSource(ctx.sourceSnapshot);
    ctx.mutationPhase = "mutating";
    sourceMutationStarted = true;
    if (removeSpan) removeSpan();
    if (ctx.replaceShape) {
      var deletionError = null;
      try { source.Delete(); } catch (error) { deletionError = error; }
      if (Number(slide.Shapes.Count) === originalCount && shapeIsAt(slide, stage, sourcePosition)) {
        // A host may throw after completing Delete; the verified final state wins.
      } else if (Number(slide.Shapes.Count) === originalCount + 1 && shapeIsAt(slide, source, sourcePosition)) {
        throw deletionError || new Error("The source shape was not removed.");
      } else {
        throw slideRecoveryError("Source removal could not be verified; inspect the original target and replacement.");
      }
    }
    committed = true;
    ctx.mutationPhase = "committed";
    return stage;
  } catch (error) {
    if (error.eqntideRecoveryRequired) {
      ctx.mutationPhase = "recovery_required";
      retainSlideRecovery(ctx, targetLabel, error.message);
      error.message = targetLabel + ": " + error.message;
      throw error;
    }
    ctx.mutationPhase = "recovering";
    var recoveryErrors = [];
    try { if (sourceMutationStarted && restoreSpan) restoreSpan(); } catch (sourceError) { recoveryErrors.push(sourceError.message); }
    try {
      if (stage) removeSlideStage(slide, stage);
      else cleanPreparedSlideShapes(slide, originalCount);
    } catch (stageError) { recoveryErrors.push(stageError.message); }
    if (recoveryErrors.length) {
      ctx.mutationPhase = "recovery_required";
      retainSlideRecovery(ctx, targetLabel, recoveryErrors.join("; "));
      throw slideRecoveryError(targetLabel + ": recovery required: " + recoveryErrors.join("; ") + ". Original operation: " + error.message);
    }
    ctx.mutationPhase = "restored";
    throw error;
  } finally {
    g_slideMutating = previousMutating;
    ctx.recoverySnapshot = null;
    if (!committed && ctx.mutationPhase !== "recovery_required") ctx.placed = null;
  }
}

EqnTideModules.register("mutation", "ribbon");
