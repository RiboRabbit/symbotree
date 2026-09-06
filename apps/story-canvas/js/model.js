/* story-canvas schema v1 — the only persistence shape. */
(function (global) {
  const SCHEMA = "story-canvas";
  const VERSION = 1;
  const STORE_KEY = "story-canvas.v1";
  const THEMES = ["stage", "paper", "dusk"];

  const BLOCK_TYPES = [
    "title",
    "subtitle",
    "paragraph",
    "bullets",
    "numbered",
    "checklist",
    "dropdown",
    "callout",
    "metric",
    "divider",
  ];

  function uid(prefix) {
    return `${prefix}_${Math.random().toString(36).slice(2, 10)}${Date.now().toString(36).slice(-4)}`;
  }

  function now() {
    return new Date().toISOString();
  }

  function emptyDoc() {
    return {
      schema: SCHEMA,
      version: VERSION,
      id: uid("doc"),
      title: "",
      createdAt: now(),
      updatedAt: now(),
      revision: 0,
      mode: "edit",
      theme: "stage",
      blocks: [
        { id: uid("blk"), type: "title", text: "", notes: "", marks: [], coverable: false },
      ],
      sequences: [],
      coverage: { checked: [] },
      focusId: "",
    };
  }

  function migrate(raw) {
    if (!raw || typeof raw !== "object") throw new Error("Not a Story Canvas file.");
    if (raw.schema && raw.schema !== SCHEMA) {
      throw new Error("Unknown document schema: " + raw.schema);
    }
    if (raw.version != null && Number(raw.version) > VERSION) {
      throw new Error("This file needs a newer Story Canvas (v" + raw.version + ").");
    }
    const doc = emptyDoc();
    Object.assign(doc, raw);
    doc.schema = SCHEMA;
    doc.version = VERSION;
    doc.blocks = Array.isArray(raw.blocks) ? raw.blocks : doc.blocks;
    doc.sequences = Array.isArray(raw.sequences) ? raw.sequences : [];
    doc.sequences.forEach((seq) => {
      seq.frames = Array.isArray(seq.frames)
        ? seq.frames.map((frame, i) => normalizeFrame(frame, i))
        : [];
    });
    doc.coverage = raw.coverage && Array.isArray(raw.coverage.checked)
      ? { checked: raw.coverage.checked.slice() }
      : { checked: [] };
    if (typeof doc.focusId !== "string") doc.focusId = "";
    doc.revision = Number.isInteger(doc.revision) ? doc.revision : 0;
    if (!THEMES.includes(doc.theme)) doc.theme = "stage";
    doc.blocks.forEach((block) => {
      if (!block.id) block.id = uid("blk");
      if (!BLOCK_TYPES.includes(block.type)) block.type = "paragraph";
      if (!Array.isArray(block.marks)) block.marks = [];
      if (typeof block.notes !== "string") block.notes = "";
      if (block.type === "metric") block.coverable = false;
      if (Array.isArray(block.items)) {
        block.items.forEach((item) => {
          if (typeof item === "string") {
            /* ignore — migrate in place below */
          } else if (item && !item.id) item.id = uid("it");
        });
        block.items = block.items.map((item) =>
          typeof item === "string" ? { id: uid("it"), text: item } : item
        );
      }
    });
    return doc;
  }

  function validate(doc) {
    migrate(doc);
    return true;
  }

  function coverablePoints(doc) {
    const points = [];
    (doc.blocks || []).forEach((block) => {
      if (block.type === "checklist" && Array.isArray(block.items)) {
        block.items.forEach((item) => {
          points.push({ id: `${block.id}:${item.id}`, label: item.text || "Untitled check" });
        });
      } else if (block.coverable && block.type !== "metric") {
        points.push({ id: block.id, label: (block.text || block.type).slice(0, 72) });
      }
    });
    return points;
  }

  function coverageStats(doc) {
    const points = coverablePoints(doc);
    const set = new Set((doc.coverage && doc.coverage.checked) || []);
    const covered = points.filter((p) => set.has(p.id)).length;
    const total = points.length;
    const pct = total ? Math.round((covered / total) * 100) : 0;
    return { covered, total, remaining: Math.max(0, total - covered), pct, points };
  }

  function toggleCovered(doc, pointId) {
    const set = new Set(doc.coverage.checked);
    if (set.has(pointId)) set.delete(pointId);
    else set.add(pointId);
    doc.coverage.checked = Array.from(set);
    doc.updatedAt = now();
    return doc;
  }

  function remapMarks(oldText, newText, marks) {
    const src = oldText || "";
    const dest = newText || "";
    return (marks || [])
      .map((mark) => {
        const excerpt = src.slice(mark.start, mark.end);
        if (!excerpt) return null;
        if (dest.slice(mark.start, mark.end) === excerpt) return mark;
        const found = dest.indexOf(excerpt);
        if (found < 0) return null;
        return { ...mark, start: found, end: found + excerpt.length };
      })
      .filter(Boolean);
  }

  function applyText(block, next, itemId) {
    if (itemId && Array.isArray(block.items)) {
      const item = block.items.find((it) => it.id === itemId);
      if (!item) return;
      const old = item.text || "";
      item.text = next;
      block.marks = remapMarks(old, next, (block.marks || []).filter((m) => m.itemId === itemId))
        .map((m) => ({ ...m, itemId }))
        .concat((block.marks || []).filter((m) => m.itemId !== itemId));
      return;
    }
    const old = block.text || "";
    block.text = next;
    block.marks = remapMarks(old, next, (block.marks || []).filter((m) => !m.itemId));
  }

  function newBlock(type) {
    const block = {
      id: uid("blk"),
      type,
      text: "",
      notes: "",
      marks: [],
      coverable: type === "checklist",
    };
    if (["bullets", "numbered", "checklist"].includes(type)) {
      block.items = [{ id: uid("it"), text: "" }];
    }
    if (type === "dropdown") {
      block.text = "Reveal details";
      block.detail = "";
    }
    if (type === "metric") {
      block.text = "Acceptance";
      block.value = "3";
      block.hint = "must-pass checks";
      block.coverable = false;
    }
    if (type === "callout") {
      block.text = "";
      block.tone = "neutral";
    }
    return block;
  }

  const CARD_MARKS = [
    { id: "to", glyph: "→", label: "to" },
    { id: "from", glyph: "←", label: "from" },
    { id: "both", glyph: "↔", label: "both" },
    { id: "loop", glyph: "↻", label: "loop" },
    { id: "up", glyph: "↑", label: "up" },
    { id: "down", glyph: "↓", label: "down" },
    { id: "ok", glyph: "✓", label: "ok" },
    { id: "warn", glyph: "!", label: "warn" },
    { id: "same", glyph: "=", label: "same" },
    { id: "add", glyph: "+", label: "add" },
    { id: "break", glyph: "×", label: "break" },
    { id: "wait", glyph: "…", label: "wait" },
    { id: "key", glyph: "⌘", label: "key" },
  ];
  const CARD_LAYOUTS = ["stage", "split", "quote", "diagram", "compare", "steps"];
  const CARD_TONES = ["neutral", "warn", "ok", "ink", "copper"];
  const CARD_LAYOUT_INFO = [
    { id: "stage", label: "Stage" },
    { id: "split", label: "Split" },
    { id: "quote", label: "Quote" },
    { id: "diagram", label: "Diagram" },
    { id: "compare", label: "Compare" },
    { id: "steps", label: "Steps" },
  ];
  const CARD_TONE_INFO = [
    { id: "neutral", label: "Neutral" },
    { id: "warn", label: "Warn" },
    { id: "ok", label: "Ok" },
    { id: "ink", label: "Ink" },
    { id: "copper", label: "Copper" },
  ];

  function escapeHtml(value) {
    return String(value == null ? "" : value)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function cardMark(id) {
    return CARD_MARKS.find((item) => item.id === id) || { id: "", glyph: "", label: "" };
  }

  function markGlyph(id) {
    return cardMark(id).glyph;
  }

  function sanitizeHref(raw) {
    if (!raw || typeof raw !== "string") return "";
    const text = raw.trim().slice(0, 2000);
    if (!/^https?:\/\/[A-Za-z0-9._~:/?#[\]@!$&'()*+,;=%-]+$/i.test(text)) return "";
    if (/javascript:|data:/i.test(text)) return "";
    return text;
  }

  function sanitizeSvg(raw) {
    if (!raw || typeof raw !== "string") return "";
    const svg = raw.trim().slice(0, 8000);
    if (!/^<svg[\s>]/i.test(svg) || !/<\/svg>\s*$/i.test(svg)) return "";
    if (/<(script|foreignObject|iframe|object|embed)\b/i.test(svg)) return "";
    if (/javascript:|data:text\/html/i.test(svg)) return "";
    return svg.replace(/\son[a-z]+\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)/gi, "");
  }

  function normalizeSide(side) {
    if (!side || typeof side !== "object") return { kicker: "", title: "", body: "", mark: "" };
    return {
      kicker: String(side.kicker || ""),
      title: String(side.title || ""),
      body: String(side.body || ""),
      mark: String(side.mark || ""),
    };
  }

  function normalizeCardItems(items) {
    if (!Array.isArray(items)) return [];
    return items.slice(0, 6).map((item) => ({
      id: (item && item.id) || uid("it"),
      mark: (item && item.mark) || "",
      text: String((item && (item.text || item.label)) || ""),
    })).filter((item) => item.text);
  }

  function cardHasContent(frame) {
    if (!frame) return false;
    const sideHas = (side) => side && (side.title || side.body || side.kicker || side.mark);
    return Boolean(
      frame.title ||
        frame.body ||
        frame.mark ||
        frame.svg ||
        frame.kicker ||
        frame.footer ||
        frame.markLabel ||
        (frame.items && frame.items.length) ||
        sideHas(frame.left) ||
        sideHas(frame.right)
    );
  }

  function parseCardItemLines(text) {
    return String(text || "")
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean)
      .slice(0, 6)
      .map((line) => {
        const known = CARD_MARKS.find((item) => line === item.id || line.startsWith(item.id + " "));
        if (!known) return { mark: "", text: line };
        const rest = line.slice(known.id.length).trim();
        return { mark: known.id, text: rest || known.label };
      });
  }

  function renderCardHtml(frame) {
    const f = frame || {};
    const layout = CARD_LAYOUTS.includes(f.layout) ? f.layout : "stage";
    const mark = cardMark(f.mark);
    const kicker = f.kicker ? `<p class="card-kicker">${escapeHtml(f.kicker)}</p>` : "";
    const title = f.title ? `<h3 class="card-title">${escapeHtml(f.title)}</h3>` : "";
    const body = f.body ? `<p class="card-body">${escapeHtml(f.body)}</p>` : "";
    const footer = f.footer ? `<p class="card-footer">${escapeHtml(f.footer)}</p>` : "";
    const markLabel = f.markLabel
      ? `<span class="card-mark-label">${escapeHtml(f.markLabel)}</span>`
      : "";
    const badge = f.mark
      ? `<div class="card-mark is-on" aria-hidden="true"><span>${escapeHtml(mark.glyph)}</span>${markLabel}</div>`
      : "";
    const svg = f.svg ? `<div class="card-svg">${sanitizeSvg(f.svg)}</div>` : "";
    if (layout === "quote") {
      const cite = f.title ? `<cite class="card-cite">${escapeHtml(f.title)}</cite>` : "";
      return `${kicker}<blockquote class="card-quote">${escapeHtml(f.body || "")}</blockquote>${cite}${footer}`;
    }
    if (layout === "diagram") {
      return `${kicker}${title}${svg}${body}${footer}`;
    }
    if (layout === "compare") {
      const col = (side, label) => {
        const s = side || {};
        const m = cardMark(s.mark);
        const mk = s.mark ? `<span class="card-col-mark">${escapeHtml(m.glyph)}</span>` : "";
        return `<div class="card-col" data-side="${label}">${
          s.kicker ? `<p class="card-kicker">${escapeHtml(s.kicker)}</p>` : ""
        }<h4 class="card-col-title">${mk}${escapeHtml(s.title || "")}</h4><p class="card-body">${escapeHtml(s.body || "")}</p></div>`;
      };
      return `${kicker}${title}${body}<div class="card-cols">${col(f.left, "left")}${col(f.right, "right")}</div>${footer}`;
    }
    if (layout === "steps") {
      const items = (Array.isArray(f.items) ? f.items : [])
        .map((it, i) => {
          const m = cardMark(it && it.mark);
          const glyph = it && it.mark ? escapeHtml(m.glyph) : String(i + 1);
          return `<li class="card-step"><span class="card-step-mark">${glyph}</span><span class="card-step-text">${escapeHtml((it && it.text) || "")}</span></li>`;
        })
        .join("");
      return `${kicker}${title}${body}<ol class="card-steps">${items}</ol>${footer}`;
    }
    if (layout === "split") {
      return `<div class="card-split">${badge}<div class="card-copy">${kicker}${title}${body}${footer}</div></div>${svg}`;
    }
    return `${badge}${kicker}${title}${body}${svg}${footer}`;
  }

  function normalizeFrame(frame, index) {
    const src = (frame && frame.src) || "";
    let kind = frame && frame.kind;
    if (kind !== "card" && kind !== "image") {
      kind = src || !cardHasContent(frame) ? "image" : "card";
    }
    const layout = frame && CARD_LAYOUTS.includes(frame.layout) ? frame.layout : "stage";
    const tone = frame && CARD_TONES.includes(frame.tone) ? frame.tone : "neutral";
    return {
      id: (frame && frame.id) || uid("frm"),
      name: (frame && frame.name) || (kind === "card" ? cardName(index) : frameName(index)),
      kind,
      src: kind === "image" ? src : "",
      caption: (frame && frame.caption) || "",
      href: sanitizeHref((frame && frame.href) || ""),
      title: (frame && frame.title) || "",
      body: (frame && frame.body) || "",
      kicker: (frame && frame.kicker) || "",
      footer: (frame && frame.footer) || "",
      mark: (frame && frame.mark) || "",
      markLabel: (frame && frame.markLabel) || "",
      layout,
      tone,
      items: normalizeCardItems(frame && frame.items),
      left: normalizeSide(frame && frame.left),
      right: normalizeSide(frame && frame.right),
      svg: sanitizeSvg((frame && frame.svg) || ""),
    };
  }

  function newSequence(label, frames) {
    return {
      id: uid("seq"),
      label: label || "sequence",
      frames: (frames || []).map((frame, i) => normalizeFrame(frame, i)),
    };
  }

  function moveBlock(doc, id, delta) {
    const idx = doc.blocks.findIndex((block) => block.id === id);
    const next = idx + delta;
    if (idx < 0 || next < 0 || next >= doc.blocks.length) return false;
    const [block] = doc.blocks.splice(idx, 1);
    doc.blocks.splice(next, 0, block);
    doc.updatedAt = now();
    return true;
  }

  function nextTheme(theme) {
    const idx = THEMES.indexOf(theme);
    return THEMES[(idx + 1) % THEMES.length];
  }

  function snapshot(doc) {
    return JSON.stringify(doc);
  }

  function baseTitle(title) {
    let text = String(title || "Untitled").trim();
    while (/^copy of\s+/i.test(text)) text = text.replace(/^copy of\s+/i, "").trim();
    text = text.replace(/\s+\(\d+\)$/, "").trim();
    return text || "Untitled";
  }

  function nextCopyTitle(title, existing) {
    const base = baseTitle(title);
    const taken = new Set((existing || []).map((item) => String(item || "")));
    let n = 2;
    let next = `${base} (${n})`;
    while (taken.has(next)) {
      n += 1;
      next = `${base} (${n})`;
    }
    return next;
  }

  function sameContent(a, b) {
    if (!a || !b) return false;
    const pick = (doc) =>
      JSON.stringify({
        title: doc.title || "",
        theme: doc.theme || "stage",
        blocks: doc.blocks || [],
        sequences: doc.sequences || [],
        coverage: (doc.coverage && doc.coverage.checked) || [],
      });
    return pick(a) === pick(b);
  }

  function frameName(index) {
    const words = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    return "img " + (words[index] || String(index + 1));
  }

  function cardName(index) {
    const words = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    return "card " + (words[index] || String(index + 1));
  }

  const svg = (bg, label, sub) =>
    "data:image/svg+xml," +
    encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" width="960" height="540" viewBox="0 0 960 540">
        <rect width="960" height="540" fill="${bg}"/>
        <text x="80" y="250" fill="#f7f3ea" font-family="Georgia,serif" font-size="48">${label}</text>
        <text x="80" y="310" fill="#e8d9c4" font-family="system-ui,sans-serif" font-size="22">${sub}</text>
      </svg>`
    );

  function sampleDoc() {
    const title = newBlock("title");
    title.text = "Retry on 429";
    title.notes = "Open with the user-visible failure, not the status code.";
    const sub = newBlock("subtitle");
    sub.text = "Dev → QA  ·  checkout payments  ·  12 min walkthrough";
    const m1 = newBlock("metric");
    m1.text = "Must pass";
    m1.value = "3";
    m1.hint = "acceptance checks";
    const m2 = newBlock("metric");
    m2.text = "Risk";
    m2.value = "Med";
    m2.hint = "double-charge if replay is naive";
    const m3 = newBlock("metric");
    m3.text = "Surface";
    m3.value = "API";
    m3.hint = "POST /v2/charges";
    const para = newBlock("paragraph");
    para.text =
      "When the processor returns 429, we no longer fail the charge. The client follows this timeline and retries with the same idempotency key.";
    para.notes = "Click timeline when they ask what the client actually does.";
    const seq = newSequence("timeline", [
      { src: svg("#1c1917", "1  ·  request", "POST /v2/charges  ·  key=idem_9f"), caption: "First attempt leaves the checkout." },
      { src: svg("#3f2a1d", "2  ·  429", "Retry-After: 400ms  ·  do not create a new key"), caption: "Backoff. Same key. Same body." },
      { src: svg("#1d3228", "3  ·  201", "Charge created once. UI shows paid."), caption: "Success path QA must see in the network panel." },
      {
        kind: "card",
        layout: "steps",
        tone: "ink",
        kicker: "The relationship",
        title: "Same key",
        body: "A new key is a second charge.",
        mark: "loop",
        markLabel: "one charge",
        items: [
          { mark: "to", text: "POST /v2/charges with idem_9f" },
          { mark: "wait", text: "429 · Retry-After 400ms" },
          { mark: "ok", text: "Retry the same body · 201" },
        ],
        footer: "Do not mint a second key.",
        caption: "Say this if they ask why a new key would double-charge.",
      },
    ]);
    const start = para.text.indexOf("timeline");
    para.marks = [
      { id: uid("mk"), kind: "sequence", start, end: start + 8, sequenceId: seq.id },
    ];
    const bullets = newBlock("bullets");
    bullets.items = [
      { id: uid("it"), text: "Retry budget is three attempts, then a typed error." },
      { id: uid("it"), text: "Idempotency key is created once, on the first click." },
      { id: uid("it"), text: "The receipt page waits; it does not double-submit." },
    ];
    const drop = newBlock("dropdown");
    drop.text = "Edge cases we already handled";
    drop.detail =
      "Offline → queued. 409 conflict → show existing charge. User navigates away → request still owns the key. Do not open a second checkout tab in the same session.";
    const checks = newBlock("checklist");
    checks.items = [
      { id: uid("it"), text: "Throttle the sandbox; confirm three attempts in DevTools." },
      { id: uid("it"), text: "Hard-refresh mid-retry — still one charge." },
      { id: uid("it"), text: "Receipt matches the processor dashboard." },
    ];
    checks.notes = "Tick each as QA reproduces. Do not skip the hard-refresh.";
    const call = newBlock("callout");
    call.tone = "warn";
    call.text = "Do not generate a new idempotency key on retry. That is the regression.";
    call.notes = "Pause here. This is the only regression that matters.";
    const doc = emptyDoc();
    doc.title = title.text;
    doc.blocks = [title, sub, m1, m2, m3, para, bullets, drop, checks, call];
    doc.sequences = [seq];
    return doc;
  }

  function starter(kind) {
    if (kind === "feature") return sampleDoc();
    if (kind === "qa") {
      const doc = emptyDoc();
      const title = newBlock("title");
      title.text = "QA findings";
      const sub = newBlock("subtitle");
      sub.text = "QA → Dev  ·  what failed and how to see it";
      const call = newBlock("callout");
      call.tone = "warn";
      call.text = "Severity and owner go here. Keep the page to the failures.";
      call.notes = "Say who owns the fix before walking the repro.";
      const checks = newBlock("checklist");
      checks.items = [
        { id: uid("it"), text: "Finding one — attach a repro sequence to the control name." },
        { id: uid("it"), text: "Finding two" },
      ];
      doc.title = title.text;
      doc.blocks = [title, sub, call, checks];
      return doc;
    }
    if (kind === "lecture") {
      const doc = emptyDoc();
      const title = newBlock("title");
      title.text = "Lecture notes";
      title.notes = "One claim. Then the picture. Then what they try tonight.";
      const sub = newBlock("subtitle");
      sub.text = "One idea per page. Select the term, attach the diagram frames.";
      const metric = newBlock("metric");
      metric.text = "Result";
      metric.value = "—";
      metric.hint = "the number you want them to remember";
      const bullets = newBlock("bullets");
      bullets.items = [
        { id: uid("it"), text: "Claim" },
        { id: uid("it"), text: "Why it is true" },
        { id: uid("it"), text: "What to try tonight" },
      ];
      doc.title = title.text;
      doc.blocks = [title, sub, metric, bullets];
      return doc;
    }
    return emptyDoc();
  }

  global.StoryModel = {
    SCHEMA,
    VERSION,
    STORE_KEY,
    THEMES,
    BLOCK_TYPES,
    uid,
    now,
    emptyDoc,
    migrate,
    validate,
    coverablePoints,
    coverageStats,
    toggleCovered,
    remapMarks,
    applyText,
    newBlock,
    CARD_MARKS,
    CARD_LAYOUTS,
    CARD_TONES,
    CARD_LAYOUT_INFO,
    CARD_TONE_INFO,
    escapeHtml,
    cardMark,
    markGlyph,
    cardHasContent,
    parseCardItemLines,
    renderCardHtml,
    sanitizeHref,
    sanitizeSvg,
    normalizeFrame,
    newSequence,
    moveBlock,
    nextTheme,
    snapshot,
    baseTitle,
    nextCopyTitle,
    sameContent,
    frameName,
    cardName,
    sampleDoc,
    starter,
  };
})(window);
