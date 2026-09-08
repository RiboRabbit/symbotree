(function () {
  const M = window.StoryModel;
  const API = window.StoryAPI;
  const $ = (sel, root) => (root || document).querySelector(sel);
  const $$ = (sel, root) => Array.from((root || document).querySelectorAll(sel));

  let doc = M.emptyDoc();
  let selectedBlock = null;
  let lightbox = null;
  let saveTimer = 0;
  let slashAt = null;
  let showNotes = false;
  let swipeX = 0;
  let undoStack = [];
  let typingUndo = false;
  let conflictStory = null;
  const TYPE_MARK = {
    title: "Aa",
    subtitle: "Sb",
    paragraph: "¶",
    bullets: "•",
    numbered: "1.",
    checklist: "✓",
    dropdown: "▾",
    callout: "!",
    metric: "#",
    divider: "—",
  };

  function hashId() {
    const raw = (location.hash || "").replace(/^#/, "");
    return raw && raw.indexOf("doc_") === 0 ? raw : "";
  }

  function setHash(id) {
    if (id && location.hash !== "#" + id) history.replaceState(null, "", "#" + id);
  }

  function loadLocal() {
    try {
      const raw = localStorage.getItem(M.STORE_KEY);
      if (!raw) return M.emptyDoc();
      return M.migrate(JSON.parse(raw));
    } catch (err) {
      console.warn(err);
      return M.emptyDoc();
    }
  }

  function persistLocal() {
    localStorage.setItem(M.STORE_KEY, JSON.stringify(doc));
    API.remember(doc.id);
  }

  function pushUndo() {
    undoStack.push(M.snapshot(doc));
    if (undoStack.length > 30) undoStack.shift();
  }

  function noteTyping() {
    if (!typingUndo) {
      pushUndo();
      typingUndo = true;
    }
  }

  function setStatus(text) {
    const el = $("#status");
    if (!el || el.textContent === text) return;
    el.textContent = text;
    el.classList.remove("is-flash");
    void el.offsetWidth;
    el.classList.add("is-flash");
  }

  function markEnter(id) {
    const node = document.querySelector(`[data-id="${id}"]`);
    if (!node) return;
    node.classList.add("is-enter");
    node.addEventListener("animationend", () => node.classList.remove("is-enter"), { once: true });
  }

  function hideConflict() {
    conflictStory = null;
    $("#conflict").hidden = true;
  }

  function showConflict(story) {
    conflictStory = story;
    $("#conflict").hidden = false;
  }

  function applyTheme() {
    const theme = doc.theme || "stage";
    document.body.dataset.theme = theme;
    $("#btn-theme").textContent = theme.charAt(0).toUpperCase() + theme.slice(1);
  }

  function paintBeat() {
    const beats = walkable();
    const idx = Math.max(0, beats.findIndex((b) => b.id === selectedBlock));
    const label = beats.length ? `Beat ${idx + 1}/${beats.length}` : "";
    const stats = M.coverageStats(doc);
    $("#beat").textContent = doc.mode === "present" ? label : "";
    $("#notes-beat").textContent = label;
    const hud = $("#present-hud");
    if (hud) {
      hud.hidden = doc.mode !== "present";
      $("#present-title").textContent = doc.title || "Untitled story";
      $("#present-beat").textContent = label;
      $("#present-cover").textContent = stats.total ? `${stats.pct}% covered` : "No coverage points";
      $("#present-bar").style.width = beats.length ? `${((idx + 1) / beats.length) * 100}%` : "0%";
    }
  }

  function isNarrow() {
    return window.matchMedia("(max-width: 860px)").matches;
  }

  function collapseRail() {
    document.body.classList.toggle("rail-min", isNarrow());
  }

  async function persist(retry) {
    doc.updatedAt = M.now();
    persistLocal();
    const stats = M.coverageStats(doc);
    let where = "this browser";
    if (conflictStory) {
      setStatus(`Paused · resolve the conflict · ${stats.covered}/${stats.total} covered`);
      return;
    }
    if (API.available) {
      try {
        const saved = await API.put(doc);
        doc.revision = saved.revision;
        if (saved.updatedAt) doc.updatedAt = saved.updatedAt;
        persistLocal();
        hideConflict();
        where = "this host";
      } catch (err) {
        if (err && err.status === 409 && err.payload && err.payload.story) {
          const theirs = err.payload.story;
          if (M.sameContent(doc, theirs)) {
            doc.revision = theirs.revision;
            persistLocal();
            if (!retry) {
              await persist(true);
              return;
            }
            where = "this host";
          } else {
            showConflict(theirs);
            where = "conflict · another device saved first";
          }
        } else {
          where = "browser only · " + err.message;
        }
      }
    }
    setStatus(`Saved on ${where} · ${stats.covered}/${stats.total} covered`);
    renderLibrary();
  }

  function scheduleSave() {
    noteTyping();
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      typingUndo = false;
      persist();
    }, 280);
  }

  function walkable() {
    return doc.blocks.filter((b) => b.type !== "divider");
  }

  function focusBlock(id, scroll) {
    selectedBlock = id;
    doc.focusId = id || "";
    $$(".block").forEach((el) => el.classList.toggle("on-stage", el.dataset.id === id));
    $$("#outline li").forEach((el) => el.classList.toggle("on", el.dataset.go === id));
    if (scroll && id) {
      const node = document.querySelector(`[data-id="${id}"]`);
      if (node) {
        node.scrollIntoView({
          behavior: "smooth",
          block: doc.mode === "present" ? "nearest" : "center",
        });
      }
    }
    paintNotes();
    paintBeat();
  }

  function stepFocus(delta) {
    const list = walkable();
    if (!list.length) return;
    const idx = Math.max(0, list.findIndex((b) => b.id === selectedBlock));
    const next = list[Math.min(list.length - 1, Math.max(0, idx + delta))];
    focusBlock(next.id, true);
    scheduleSave();
  }

  function setMode(mode) {
    doc.mode = mode;
    document.body.classList.toggle("present", mode === "present");
    $("#mode-edit").classList.toggle("on", mode === "edit");
    $("#mode-present").classList.toggle("on", mode === "present");
    if (mode === "present") {
      if (!selectedBlock) {
        const first = walkable()[0];
        if (first) selectedBlock = first.id;
      }
      const current = doc.blocks.find((b) => b.id === selectedBlock);
      if (current && current.notes) {
        showNotes = true;
        $("#btn-notes").classList.add("on");
      }
    }
    scheduleSave();
    render();
  }

  async function replaceDoc(next, syncCreate) {
    undoStack = [];
    hideConflict();
    doc = M.migrate(next);
    if (!doc.id) doc.id = M.uid("doc");
    selectedBlock = doc.focusId || (doc.blocks[0] && doc.blocks[0].id);
    setHash(doc.id);
    API.remember(doc.id);
    if (API.available && syncCreate) {
      try {
        doc = M.migrate(await API.create(doc));
      } catch (err) {
        console.warn(err);
      }
    }
    await persist();
    render();
  }

  function isEmptyStory() {
    return (
      doc.blocks.every((b) => {
        const text = (b.text || "").trim();
        const items = (b.items || []).every((it) => !(it.text || "").trim());
        return !text && items && b.type !== "divider";
      }) && doc.sequences.length === 0
    );
  }

  function outlineLabel(block) {
    if (block.type === "divider") return "—";
    if (block.type === "metric") return ((block.value || "") + " " + (block.text || "metric")).trim();
    if (block.items && block.items[0]) return block.items[0].text || block.type;
    return block.text || block.type;
  }

  function wrapMarks(text, marks, itemId) {
    const relevant = (marks || [])
      .filter((m) => (itemId ? m.itemId === itemId : !m.itemId))
      .slice()
      .sort((a, b) => a.start - b.start);
    if (!relevant.length) return escapeHtml(text || "");
    let html = "";
    let cursor = 0;
    const src = text || "";
    relevant.forEach((mark) => {
      const start = Math.max(0, Math.min(src.length, mark.start));
      const end = Math.max(start, Math.min(src.length, mark.end));
      html += escapeHtml(src.slice(cursor, start));
      const inner = escapeHtml(src.slice(start, end)) || "…";
      if (mark.kind === "sequence") {
        html += `<button type="button" class="seq" data-seq="${mark.sequenceId}">${inner}</button>`;
      } else {
        html += `<mark class="hl">${inner}</mark>`;
      }
      cursor = end;
    });
    html += escapeHtml(src.slice(cursor));
    return html;
  }

  function escapeHtml(value) {
    return String(value)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function render() {
    document.body.classList.toggle("present", doc.mode === "present");
    document.body.classList.toggle("notes-on", showNotes);
    $("#mode-edit").classList.toggle("on", doc.mode === "edit");
    $("#mode-present").classList.toggle("on", doc.mode === "present");
    if ($("#host-label")) {
      $("#host-label").textContent = API.available ? "On this host" : "This browser";
    }
    document.title = (doc.title || "Untitled") + " · Story Canvas";
    const stats = M.coverageStats(doc);
    $("#ring").style.setProperty("--pct", stats.pct);
    $("#glance-num").textContent = stats.total ? `${stats.covered} of ${stats.total}` : "0";
    $("#glance-label").textContent = stats.total ? `${stats.pct}% covered` : "no points yet";
    $("#outline").innerHTML = doc.blocks
      .map(
        (b) =>
          `<li data-go="${b.id}" class="${b.id === selectedBlock ? "on" : ""}"><i class="kind">${escapeHtml(TYPE_MARK[b.type] || "·")}</i><span>${escapeHtml(outlineLabel(b))}</span></li>`
      )
      .join("");
    $("#points").innerHTML =
      stats.points
        .map((p) => {
          const done = (doc.coverage.checked || []).includes(p.id);
          const blockId = String(p.id || "").split(":")[0];
          return `<div class="point" data-done="${done}" data-go="${escapeHtml(blockId)}"><span>${escapeHtml(p.label || "Point")}</span><em>${done ? "covered" : "open"}</em></div>`;
        })
        .join("") || `<div class="point"><span>Add a checklist to track the walk.</span></div>`;

    const paper = $("#paper");
    paper.innerHTML = "";
    groupMetrics(doc.blocks).forEach((group) => {
      if (group.kind === "metrics") {
        const wrap = document.createElement("div");
        wrap.className = "metrics";
        group.blocks.forEach((block) => wrap.appendChild(renderBlock(block)));
        paper.appendChild(wrap);
        return;
      }
      paper.appendChild(renderBlock(group.block));
    });

    if (isEmptyStory()) {
      const empty = document.createElement("div");
      empty.className = "empty";
      empty.innerHTML = `
        <p>The stage is empty. Name the story, then drop in the pieces you will talk through.</p>
        <div class="starters">
          <button type="button" data-skill="open"><strong>Write with AI</strong><em>Download the skill. Your AI writes a .story.json you Open here.</em></button>
          <button type="button" data-starter="feature"><strong>Feature walkthrough</strong><em>Dev → QA. Metrics, a timeline, and the checks that must pass.</em></button>
          <button type="button" data-starter="qa"><strong>QA findings</strong><em>QA → Dev. Severity first, then the repro sequence.</em></button>
          <button type="button" data-starter="lecture"><strong>Lecture notes</strong><em>One claim, one picture, one thing to try tonight.</em></button>
        </div>`;
      paper.appendChild(empty);
    }
    hidePop();
    applyTheme();
    focusBlock(selectedBlock || doc.focusId, false);
    paintNotes();
    paintBeat();
  }

  function groupMetrics(blocks) {
    const out = [];
    let bucket = [];
    const flush = () => {
      if (bucket.length === 1) out.push({ kind: "block", block: bucket[0] });
      else if (bucket.length > 1) out.push({ kind: "metrics", blocks: bucket.slice() });
      bucket = [];
    };
    blocks.forEach((block) => {
      if (block.type === "metric") bucket.push(block);
      else {
        flush();
        out.push({ kind: "block", block });
      }
    });
    flush();
    return out;
  }

  function renderBlock(block) {
    const el = document.createElement("div");
    el.className = "block";
    el.dataset.type = block.type;
    el.dataset.id = block.id;
    if (block.tone) el.dataset.tone = block.tone;
    if (doc.mode === "edit") {
      const handles = document.createElement("div");
      handles.className = "handles";
      handles.innerHTML = `<button type="button" class="handle" data-move="-1" title="Move up">↑</button>
        <button type="button" class="handle" data-move="1" title="Move down">↓</button>
        <button type="button" class="handle" data-rm title="Remove block">×</button>`;
      handles.addEventListener("click", (ev) => {
        ev.stopPropagation();
        const move = ev.target.closest("[data-move]");
        if (move) {
          pushUndo();
          if (M.moveBlock(doc, block.id, Number(move.dataset.move))) {
            selectedBlock = block.id;
            persist();
            render();
          }
          return;
        }
        if (ev.target.closest("[data-rm]")) removeBlock(block.id);
      });
      el.appendChild(handles);
    }
    el.addEventListener("click", () => focusBlock(block.id, false));

    if (block.type === "divider") {
      el.appendChild(document.createElement("hr"));
      return el;
    }
    if (block.type === "metric") {
      el.className += " metric";
      el.innerHTML = `<div class="k" data-ed="text" contenteditable="${doc.mode === "edit"}">${escapeHtml(block.text || "")}</div>
        <div class="v" data-ed="value" contenteditable="${doc.mode === "edit"}">${escapeHtml(block.value || "")}</div>
        <div class="h" data-ed="hint" contenteditable="${doc.mode === "edit"}">${escapeHtml(block.hint || "")}</div>`;
      bindFields(el, block);
      return el;
    }
    if (block.type === "dropdown") {
      const det = document.createElement("details");
      det.className = "dropdown";
      det.open = doc.mode === "edit";
      det.innerHTML = `<summary class="editable" data-ed="text" data-ph="Reveal heading">${wrapMarks(block.text, block.marks)}</summary>
        <div class="detail editable" data-ed="detail" data-ph="Hidden until opened">${escapeHtml(block.detail || "")}</div>`;
      el.appendChild(det);
      bindFields(el, block);
      bindSeqButtons(el);
      appendNotes(el, block);
      return el;
    }
    if (["bullets", "numbered", "checklist"].includes(block.type)) {
      const list = document.createElement(block.type === "numbered" ? "ol" : "ul");
      list.className = block.type === "checklist" ? "checks" : "list";
      (block.items || []).forEach((item) => {
        const li = document.createElement("li");
        const pointId = `${block.id}:${item.id}`;
        if (block.type === "checklist") {
          const box = document.createElement("input");
          box.type = "checkbox";
          box.checked = (doc.coverage.checked || []).includes(pointId);
          box.addEventListener("change", () => {
            pushUndo();
            M.toggleCovered(doc, pointId);
            persist();
            render();
          });
          li.appendChild(box);
        }
        const span = document.createElement("div");
        span.className = "editable item";
        span.dataset.item = item.id;
        span.dataset.ph = "List item";
        span.contentEditable = doc.mode === "edit" ? "true" : "false";
        span.innerHTML = wrapMarks(item.text, block.marks, item.id);
        bindEditable(span, block, item.id);
        li.appendChild(span);
        list.appendChild(li);
      });
      el.appendChild(list);
      bindSeqButtons(el);
      appendNotes(el, block);
      return el;
    }

    const node = document.createElement("div");
    node.className = "editable";
    node.dataset.ed = "text";
    node.dataset.ph =
      block.type === "title"
        ? "Name this story…"
        : block.type === "subtitle"
          ? "Audience, time, or one-line intent"
          : "Write the next beat. Type / for blocks.";
    node.contentEditable = doc.mode === "edit" ? "true" : "false";
    node.innerHTML = wrapMarks(block.text, block.marks);
    el.appendChild(node);
    bindEditable(node, block);
    bindSeqButtons(el);
    if (block.type === "callout") appendTones(el, block);
    appendNotes(el, block);
    return el;
  }

  function appendTones(el, block) {
    if (doc.mode !== "edit") return;
    const tones = document.createElement("div");
    tones.className = "tones";
    ["neutral", "warn", "ok"].forEach((tone) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "tone" + ((block.tone || "neutral") === tone ? " on" : "");
      btn.dataset.tone = tone;
      btn.title = tone;
      btn.addEventListener("click", (ev) => {
        ev.stopPropagation();
        pushUndo();
        block.tone = tone;
        persist();
        render();
      });
      tones.appendChild(btn);
    });
    el.appendChild(tones);
  }

  function appendNotes(el, block) {
    if (doc.mode !== "edit") return;
    if (["title", "subtitle", "divider", "metric"].includes(block.type)) return;
    const wrap = document.createElement("div");
    wrap.className = "notes-wrap";
    const lab = document.createElement("span");
    lab.className = "notes-lab";
    lab.textContent = "Speaker notes";
    const notes = document.createElement("textarea");
    notes.className = "notes-field";
    notes.placeholder = "Only you see these in Present";
    notes.value = block.notes || "";
    notes.addEventListener("input", () => {
      block.notes = notes.value;
      scheduleSave();
      paintNotes();
    });
    wrap.appendChild(lab);
    wrap.appendChild(notes);
    el.appendChild(wrap);
  }

  function paintNotes() {
    const tray = $("#notes-tray");
    const block = doc.blocks.find((b) => b.id === selectedBlock);
    const text = (block && block.notes) || "";
    tray.hidden = !(showNotes && doc.mode === "present");
    $("#notes-body").textContent = text || "No notes on this beat.";
    paintBeat();
  }

  function bindFields(el, block) {
    $$("[data-ed]", el).forEach((node) => {
      node.contentEditable = doc.mode === "edit" ? "true" : "false";
      node.addEventListener("input", () => {
        noteTyping();
        block[node.dataset.ed] = node.textContent;
        if (block.type === "title" && node.dataset.ed === "text") doc.title = block.text;
        scheduleSave();
      });
    });
  }

  function bindEditable(node, block, itemId) {
    node.addEventListener("input", () => {
      noteTyping();
      const text = node.innerText.replace(/\u00a0/g, " ");
      if (text === "/" && !itemId && block.type === "paragraph") {
        slashAt = block.id;
        showSlash(node);
      } else {
        hideSlash();
      }
      M.applyText(block, text.replace(/^\//, ""), itemId);
      if (block.type === "title") doc.title = block.text;
      scheduleSave();
    });
    node.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter" && !ev.shiftKey && itemId) {
        ev.preventDefault();
        const items = block.items;
        const idx = items.findIndex((it) => it.id === itemId);
        items.splice(idx + 1, 0, { id: M.uid("it"), text: "" });
        persist();
        render();
        focusItem(block.id, items[idx + 1].id);
      }
      if (ev.key === "Backspace" && itemId && !(block.items.find((it) => it.id === itemId).text || "")) {
        if (block.items.length > 1) {
          ev.preventDefault();
          block.items = block.items.filter((it) => it.id !== itemId);
          persist();
          render();
        }
      }
    });
    node.addEventListener("mouseup", () => onSelect(block, itemId));
    node.addEventListener("keyup", () => onSelect(block, itemId));
  }

  function bindSeqButtons(root) {
    $$(".seq", root).forEach((btn) => {
      btn.addEventListener("click", (ev) => {
        ev.preventDefault();
        ev.stopPropagation();
        openLightbox(btn.dataset.seq, 0);
      });
    });
  }

  function focusItem(blockId, itemId) {
    const node = document.querySelector(`[data-id="${blockId}"] [data-item="${itemId}"]`);
    if (node) placeCaret(node);
  }

  function placeCaret(node) {
    node.focus();
    const range = document.createRange();
    range.selectNodeContents(node);
    range.collapse(false);
    const sel = window.getSelection();
    sel.removeAllRanges();
    sel.addRange(range);
  }

  function removeBlock(id) {
    if (doc.blocks.length === 1) return;
    pushUndo();
    doc.blocks = doc.blocks.filter((b) => b.id !== id);
    persist();
    render();
  }

  function insertBlock(type, afterId) {
    pushUndo();
    const block = M.newBlock(type);
    const idx = afterId ? doc.blocks.findIndex((b) => b.id === afterId) : doc.blocks.length - 1;
    doc.blocks.splice(Math.max(0, idx) + 1, 0, block);
    selectedBlock = block.id;
    persist();
    render();
    markEnter(block.id);
  }

  function onSelect(block, itemId) {
    if (doc.mode !== "edit") return;
    const sel = window.getSelection();
    if (!sel || sel.isCollapsed || !sel.toString().trim()) {
      hidePop();
      return;
    }
    const text = sel.toString();
    const range = sel.getRangeAt(0);
    const rect = range.getBoundingClientRect();
    const host = range.startContainer.parentElement && range.startContainer.parentElement.closest(".editable");
    if (!host) return;
    const full = host.innerText;
    const start = Math.max(0, full.indexOf(text));
    showPop(rect, {
      text,
      start,
      end: start + text.length,
      blockId: block.id,
      itemId,
    });
  }

  function showPop(rect, payload) {
    const pop = $("#pop");
    pop.hidden = false;
    pop.style.left = `${rect.left + window.scrollX}px`;
    pop.style.top = `${rect.top + window.scrollY - 44}px`;
    pop.dataset.payload = JSON.stringify(payload);
  }
  function hidePop() {
    $("#pop").hidden = true;
  }
  function showSlash(node) {
    const box = $("#slash");
    const rect = node.getBoundingClientRect();
    box.hidden = false;
    box.style.left = `${rect.left + window.scrollX}px`;
    box.style.top = `${rect.bottom + window.scrollY + 6}px`;
  }
  function hideSlash() {
    $("#slash").hidden = true;
    slashAt = null;
  }

  function addMark(kind) {
    const pop = $("#pop");
    const payload = JSON.parse(pop.dataset.payload || "null");
    if (!payload) return;
    const block = doc.blocks.find((b) => b.id === payload.blockId);
    if (!block) return;
    if (kind === "highlight") {
      pushUndo();
      block.marks.push({
        id: M.uid("mk"),
        kind: "highlight",
        start: payload.start,
        end: payload.end,
        itemId: payload.itemId,
      });
      persist();
      hidePop();
      render();
      return;
    }
    openSequenceEditor(payload);
  }

  function openSequenceEditor(payload) {
    hidePop();
    const dlg = $("#seq-modal");
    dlg.hidden = false;
    dlg.classList.remove("is-open");
    void dlg.offsetWidth;
    dlg.classList.add("is-open");
    dlg.dataset.payload = JSON.stringify(payload);
    $("#seq-label").value = payload.text.trim();
    $("#seq-error").textContent = "";
    $("#frames").innerHTML = "";
    addFrameRow();
  }

  async function assignFrameImage(row, file) {
    if (!file || !String(file.type || "").startsWith("image/")) {
      $("#seq-error").textContent = "Drop an image file.";
      return;
    }
    const img = $("img", row);
    try {
      if (API.available) {
        const src = await API.upload(doc.id, file);
        img.src = src;
        row.dataset.src = src;
      } else {
        const src = await new Promise((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(reader.result);
          reader.onerror = () => reject(new Error("Could not read that file."));
          reader.readAsDataURL(file);
        });
        img.src = src;
        row.dataset.src = src;
      }
      $("#seq-error").textContent = "";
      syncDropzone(row);
    } catch (err) {
      $("#seq-error").textContent = err.message;
    }
  }

  function syncDropzone(row) {
    const zone = $(".dropzone", row);
    const copy = $(".dropzone-copy", row);
    if (!zone || !copy) return;
    const set = Boolean(row.dataset.src);
    zone.classList.toggle("is-set", set);
    copy.innerHTML = set ? "Replace picture — drop or <em>browse</em>" : "Drop a picture or <em>browse</em>";
  }

  function bindDropzone(row) {
    const zone = $(".dropzone", row);
    const input = $("input[type=file]", row);
    if (!zone || !input) return;
    const pick = () => input.click();
    zone.addEventListener("click", (ev) => {
      if (ev.target === input) return;
      pick();
    });
    zone.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter" || ev.key === " ") {
        ev.preventDefault();
        pick();
      }
    });
    input.addEventListener("change", (ev) => {
      const file = ev.target.files && ev.target.files[0];
      if (file) assignFrameImage(row, file);
    });
    ["dragenter", "dragover"].forEach((name) => {
      zone.addEventListener(name, (ev) => {
        ev.preventDefault();
        zone.classList.add("is-drag");
      });
    });
    zone.addEventListener("dragleave", () => zone.classList.remove("is-drag"));
    zone.addEventListener("drop", (ev) => {
      ev.preventDefault();
      zone.classList.remove("is-drag");
      const file = ev.dataTransfer && ev.dataTransfer.files && ev.dataTransfer.files[0];
      if (file) assignFrameImage(row, file);
    });
    syncDropzone(row);
  }

  function addFrameRow(frame) {
    if (frame && frame.kind === "card") {
      addCardRow(frame);
      return;
    }
    const row = document.createElement("div");
    row.className = "frame is-enter";
    row.dataset.kind = "image";
    const idx = $$("#frames .frame").length;
    row.innerHTML = `
      <img alt="" />
      <div>
        <strong>${M.frameName(idx)}</strong>
        <div class="dropzone" tabindex="0" role="button">
          <input type="file" accept="image/*" hidden />
          <span class="dropzone-copy">Drop a picture or <em>browse</em></span>
        </div>
        <input type="text" class="cap" placeholder="Caption (optional)" value="${escapeHtml((frame && frame.caption) || "")}" />
        <input type="url" class="href" placeholder="Link — https://…" value="${escapeHtml((frame && frame.href) || "")}" />
      </div>
      <button type="button" class="ghost ink rm">Remove</button>`;
    const img = $("img", row);
    if (frame && frame.src) {
      img.src = frame.src;
      row.dataset.src = frame.src;
    }
    bindDropzone(row);
    $(".rm", row).addEventListener("click", () => row.remove());
    $("#frames").appendChild(row);
  }

  function chipRow(kind, items, current) {
    return items
      .map((item) => {
        const id = item.id || item;
        const label = item.label || item;
        const glyph = item.glyph || item;
        return `<button type="button" class="mark-chip${current === id ? " on" : ""}" data-${kind}="${id}" title="${label}">${glyph}</button>`;
      })
      .join("");
  }

  function markOptions(current) {
    const selected = current || "";
    const blank = `<option value=""${selected ? "" : " selected"}>No mark</option>`;
    const opts = M.CARD_MARKS.map((item) =>
      `<option value="${item.id}"${selected === item.id ? " selected" : ""}>${item.glyph} ${item.label}</option>`
    ).join("");
    return blank + opts;
  }

  function addCardRow(frame) {
    const row = document.createElement("div");
    const layout = (frame && frame.layout) || "stage";
    const tone = (frame && frame.tone) || "neutral";
    row.className = "frame is-card is-enter";
    row.dataset.kind = "card";
    row.dataset.mark = (frame && frame.mark) || "";
    row.dataset.layout = layout;
    row.dataset.tone = tone;
    const idx = $$("#frames .frame").length;
    const layouts = M.CARD_LAYOUT_INFO.map((item) => ({ id: item.id, label: item.label, glyph: item.label }));
    const tones = M.CARD_TONE_INFO.map((item) => ({ id: item.id, label: item.label, glyph: item.label }));
    const items = ((frame && frame.items) || [])
      .map((item) => (item.mark ? `${item.mark} ${item.text}` : item.text))
      .join("\n");
    const left = (frame && frame.left) || {};
    const right = (frame && frame.right) || {};
    row.innerHTML = `
      <div class="card-preview" aria-hidden="true" data-layout="${layout}" data-tone="${tone}">${M.markGlyph(row.dataset.mark) || "◇"}</div>
      <div>
        <strong>${M.cardName(idx)}</strong>
        <div class="mark-row" data-row="layout">${chipRow("layout", layouts, layout)}</div>
        <div class="mark-row" data-row="tone">${chipRow("tone", tones, tone)}</div>
        <div class="mark-row" data-row="mark">${chipRow("mark", M.CARD_MARKS, row.dataset.mark)}</div>
        <input type="text" class="card-kicker" placeholder="Kicker — AUDIENCE or THE RULE" value="${escapeHtml((frame && frame.kicker) || "")}" />
        <input type="text" class="card-title" placeholder="Title — the relationship in a few words" value="${escapeHtml((frame && frame.title) || "")}" />
        <input type="text" class="card-mark-label" placeholder="Mark label — under the glyph" value="${escapeHtml((frame && frame.markLabel) || "")}" />
        <textarea class="card-body" placeholder="Body — one breath. What to say while this card is up.">${escapeHtml((frame && frame.body) || "")}</textarea>
        <div class="card-extra compare-grid" data-for="compare">
          <div>
            <select class="card-left-mark">${markOptions(left.mark)}</select>
            <input type="text" class="card-left-kicker" placeholder="Left kicker — Naive" value="${escapeHtml(left.kicker || "")}" />
            <input type="text" class="card-left-title" placeholder="Left title — the naive path" value="${escapeHtml(left.title || "")}" />
            <input type="text" class="card-left-body" placeholder="Left body" value="${escapeHtml(left.body || "")}" />
          </div>
          <div>
            <select class="card-right-mark">${markOptions(right.mark)}</select>
            <input type="text" class="card-right-kicker" placeholder="Right kicker — Correct" value="${escapeHtml(right.kicker || "")}" />
            <input type="text" class="card-right-title" placeholder="Right title — the correct path" value="${escapeHtml(right.title || "")}" />
            <input type="text" class="card-right-body" placeholder="Right body" value="${escapeHtml(right.body || "")}" />
          </div>
        </div>
        <div class="card-extra" data-for="steps">
          <textarea class="card-items" placeholder="Steps, one per line. Prefix with a mark: to Checkout sends POST">${escapeHtml(items)}</textarea>
        </div>
        <textarea class="card-svg" placeholder="Optional SVG — a path, an arrow, a small diagram">${escapeHtml((frame && frame.svg) || "")}</textarea>
        <input type="text" class="card-footer" placeholder="Footer — the line they should remember" value="${escapeHtml((frame && frame.footer) || "")}" />
        <input type="text" class="cap" placeholder="Caption under the stage" value="${escapeHtml((frame && frame.caption) || "")}" />
        <input type="url" class="href" placeholder="Link — https://…" value="${escapeHtml((frame && frame.href) || "")}" />
      </div>
      <button type="button" class="ghost ink rm">Remove</button>`;
    const preview = $(".card-preview", row);
    const titleEl = $(".card-title", row);
    const bodyEl = $(".card-body", row);
    const syncChrome = () => {
      $$(".card-extra", row).forEach((el) => {
        el.hidden = el.dataset.for !== row.dataset.layout;
      });
      preview.dataset.layout = row.dataset.layout;
      preview.dataset.tone = row.dataset.tone;
      preview.textContent = M.markGlyph(row.dataset.mark) || "◇";
      if (row.dataset.layout === "quote") {
        titleEl.placeholder = "Attribution — who said the rule";
        bodyEl.placeholder = "The line. Large. One breath.";
      } else if (row.dataset.layout === "compare") {
        titleEl.placeholder = "The fork — naive vs correct";
        bodyEl.placeholder = "Optional setup. The columns do the work.";
      } else if (row.dataset.layout === "steps") {
        titleEl.placeholder = "The chain — what happens in order";
        bodyEl.placeholder = "Optional. The steps carry the talk.";
      } else if (row.dataset.layout === "diagram") {
        titleEl.placeholder = "Name the picture";
        bodyEl.placeholder = "One sentence under the SVG.";
      } else if (row.dataset.layout === "split") {
        titleEl.placeholder = "The relationship";
        bodyEl.placeholder = "The mark is the idea. This explains it.";
      } else {
        titleEl.placeholder = "Title — the relationship in a few words";
        bodyEl.placeholder = "Body — one breath. What to say while this card is up.";
      }
    };
    $$("[data-layout]", row).forEach((btn) => {
      btn.addEventListener("click", () => {
        row.dataset.layout = btn.dataset.layout;
        $$("[data-layout]", row).forEach((chip) => chip.classList.toggle("on", chip === btn));
        syncChrome();
      });
    });
    $$("[data-tone]", row).forEach((btn) => {
      btn.addEventListener("click", () => {
        row.dataset.tone = btn.dataset.tone;
        $$("[data-tone]", row).forEach((chip) => chip.classList.toggle("on", chip === btn));
        syncChrome();
      });
    });
    $$("[data-mark]", row).forEach((btn) => {
      btn.addEventListener("click", () => {
        const next = row.dataset.mark === btn.dataset.mark ? "" : btn.dataset.mark;
        row.dataset.mark = next;
        $$("[data-mark]", row).forEach((chip) => chip.classList.toggle("on", chip.dataset.mark === next));
        syncChrome();
      });
    });
    syncChrome();
    $(".rm", row).addEventListener("click", () => row.remove());
    $("#frames").appendChild(row);
  }

  function readFrameRow(row, i) {
    if (row.dataset.kind === "card") {
      const title = ($(".card-title", row) && $(".card-title", row).value.trim()) || "";
      const body = ($(".card-body", row) && $(".card-body", row).value.trim()) || "";
      const kicker = ($(".card-kicker", row) && $(".card-kicker", row).value.trim()) || "";
      const footer = ($(".card-footer", row) && $(".card-footer", row).value.trim()) || "";
      const markLabel = ($(".card-mark-label", row) && $(".card-mark-label", row).value.trim()) || "";
      const svg = M.sanitizeSvg(($(".card-svg", row) && $(".card-svg", row).value) || "");
      const mark = row.dataset.mark || "";
      const items = M.parseCardItemLines($(".card-items", row) && $(".card-items", row).value);
      const left = {
        mark: ($(".card-left-mark", row) && $(".card-left-mark", row).value) || "",
        kicker: ($(".card-left-kicker", row) && $(".card-left-kicker", row).value.trim()) || "",
        title: ($(".card-left-title", row) && $(".card-left-title", row).value.trim()) || "",
        body: ($(".card-left-body", row) && $(".card-left-body", row).value.trim()) || "",
      };
      const right = {
        mark: ($(".card-right-mark", row) && $(".card-right-mark", row).value) || "",
        kicker: ($(".card-right-kicker", row) && $(".card-right-kicker", row).value.trim()) || "",
        title: ($(".card-right-title", row) && $(".card-right-title", row).value.trim()) || "",
        body: ($(".card-right-body", row) && $(".card-right-body", row).value.trim()) || "",
      };
      if (!M.cardHasContent({ title, body, mark, svg, kicker, items, left, right })) return null;
      return {
        kind: "card",
        name: M.cardName(i),
        layout: row.dataset.layout || "stage",
        tone: row.dataset.tone || "neutral",
        title,
        body,
        kicker,
        footer,
        mark,
        markLabel,
        items,
        left,
        right,
        svg,
        caption: ($(".cap", row) && $(".cap", row).value) || "",
        href: M.sanitizeHref(($(".href", row) && $(".href", row).value) || ""),
      };
    }
    const src = row.dataset.src || ($("img", row) && $("img", row).src) || "";
    if (!src || !(src.startsWith("data:image") || src.startsWith("/media/"))) return null;
    return {
      kind: "image",
      name: M.frameName(i),
      src,
      caption: ($(".cap", row) && $(".cap", row).value) || "",
      href: M.sanitizeHref(($(".href", row) && $(".href", row).value) || ""),
    };
  }

  function commitSequence() {
    const payload = JSON.parse($("#seq-modal").dataset.payload || "null");
    if (!payload) return;
    const frames = $$("#frames .frame").map(readFrameRow).filter(Boolean);
    if (!frames.length) {
      $("#seq-error").textContent = "Add a picture or a card.";
      return;
    }
    const seq = M.newSequence($("#seq-label").value || payload.text, frames);
    pushUndo();
    doc.sequences.push(seq);
    const block = doc.blocks.find((b) => b.id === payload.blockId);
    block.marks.push({
      id: M.uid("mk"),
      kind: "sequence",
      start: payload.start,
      end: payload.end,
      itemId: payload.itemId,
      sequenceId: seq.id,
    });
    $("#seq-modal").hidden = true;
    persist();
    render();
  }

  function openLightbox(seqId, index) {
    const seq = doc.sequences.find((s) => s.id === seqId);
    if (!seq || !seq.frames.length) return;
    lightbox = { seq, index: index || 0 };
    paintLightbox();
    $("#lightbox").hidden = false;
  }

  function paintLightboxImage(frame) {
    const old = $("#lb-img");
    const src = frame.src || "";
    if (old && old.getAttribute("data-src") === src && !old.hidden) {
      old.classList.remove("is-swap");
      void old.offsetWidth;
      old.classList.add("is-swap");
      return;
    }
    const img = document.createElement("img");
    img.id = "lb-img";
    img.alt = frame.name || "";
    img.dataset.src = src;
    img.hidden = false;
    img.src = src;
    if (old) old.replaceWith(img);
    void img.offsetWidth;
    img.classList.add("is-swap");
  }

  function paintLightbox() {
    if (!lightbox) return;
    const frame = lightbox.seq.frames[lightbox.index];
    const img = $("#lb-img");
    const card = $("#lb-card");
    const isCard = frame.kind === "card";
    if (img) img.hidden = isCard;
    card.hidden = !isCard;
    if (isCard) {
      if (img) {
        img.removeAttribute("src");
        img.removeAttribute("data-src");
        img.classList.remove("is-swap");
      }
      card.dataset.layout = frame.layout || "stage";
      card.dataset.tone = frame.tone || "neutral";
      card.innerHTML = M.renderCardHtml(frame);
      card.classList.remove("is-swap");
      void card.offsetWidth;
      card.classList.add("is-swap");
    } else {
      card.replaceChildren();
      delete card.dataset.layout;
      delete card.dataset.tone;
      paintLightboxImage(frame);
    }
    $("#lb-name").textContent = frame.name;
    $("#lb-cap").textContent = frame.caption || frame.title || lightbox.seq.label;
    const link = $("#lb-link");
    if (frame.href) {
      link.hidden = false;
      link.href = frame.href;
    } else {
      link.hidden = true;
      link.removeAttribute("href");
    }
    $("#lb-count").textContent = `${lightbox.index + 1} / ${lightbox.seq.frames.length}`;
  }

  function moveLightbox(delta) {
    if (!lightbox) return;
    const next = lightbox.index + delta;
    if (next < 0 || next >= lightbox.seq.frames.length) return;
    lightbox.index = next;
    paintLightbox();
  }

  function fsElement() {
    return document.fullscreenElement || document.webkitFullscreenElement || null;
  }

  function requestFs(el) {
    const fn = el.requestFullscreen || el.webkitRequestFullscreen;
    if (!fn) return Promise.reject(new Error("fullscreen unsupported"));
    return Promise.resolve(fn.call(el));
  }

  function exitFs() {
    const fn = document.exitFullscreen || document.webkitExitFullscreen;
    if (!fn) return Promise.resolve();
    return Promise.resolve(fn.call(document));
  }

  function lightboxIsFs() {
    const lb = $("#lightbox");
    return fsElement() === lb || lb.classList.contains("is-fill");
  }

  function syncLightboxFullscreenUi() {
    const btn = $("#lb-full");
    if (!btn) return;
    const on = lightboxIsFs();
    btn.setAttribute("aria-pressed", on ? "true" : "false");
    btn.classList.toggle("on", on);
    btn.textContent = on ? "Exit" : "Full";
    btn.title = on ? "Exit full screen (f or Esc)" : "Full screen (f)";
  }

  function toggleLightboxFullscreen() {
    const lb = $("#lightbox");
    if (lb.hidden) return Promise.resolve();
    if (lightboxIsFs()) {
      lb.classList.remove("is-fill");
      const leaving = fsElement() === lb ? exitFs() : Promise.resolve();
      return leaving.catch(() => {}).then(syncLightboxFullscreenUi);
    }
    return requestFs(lb).catch(() => {
      lb.classList.add("is-fill");
    }).then(syncLightboxFullscreenUi);
  }

  function closeLightbox() {
    const lb = $("#lightbox");
    lb.classList.remove("is-fill");
    if (fsElement() === lb) exitFs().catch(() => {});
    lightbox = null;
    const img = $("#lb-img");
    if (img) {
      img.removeAttribute("src");
      img.removeAttribute("data-src");
      img.classList.remove("is-swap");
    }
    lb.hidden = true;
    syncLightboxFullscreenUi();
  }

  function exportDoc() {
    const blob = new Blob([JSON.stringify(doc, null, 2)], { type: "application/json" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = (doc.title || "story").replace(/\s+/g, "-").toLowerCase() + ".story.json";
    a.click();
    URL.revokeObjectURL(a.href);
  }

  function importDoc(file) {
    const reader = new FileReader();
    reader.onload = async () => {
      try {
        const raw = JSON.parse(reader.result);
        if (API.available) {
          const story = await API.importStory(raw, false);
          await openStory(story.id);
          setStatus("Imported onto this host");
        } else {
          await replaceDoc(raw, false);
        }
      } catch (err) {
        setStatus(String(err.message || err));
      }
    };
    reader.readAsText(file);
  }

  async function renderLibrary() {
    const list = $("#library");
    if (!API.available) {
      list.innerHTML = `<li class="muted">Host store offline — this browser only.</li>`;
      return;
    }
    try {
      const stories = await API.list();
      const q = ($("#lib-search").value || "").trim().toLowerCase();
      const shown = stories.filter(
        (story) =>
          !q ||
          (story.title || "").toLowerCase().includes(q) ||
          String(story.id || "").toLowerCase().includes(q)
      );
      list.innerHTML =
        shown
          .map((story) => {
            const cover = story.coverage || {};
            const meta = [
              `${story.blockCount || 0} blocks`,
              cover.total ? `${cover.covered}/${cover.total} covered` : "",
              story.sequenceCount ? `${story.sequenceCount} seq` : "",
            ]
              .filter(Boolean)
              .join(" · ");
            const pct = cover.pct || 0;
            return `<li data-open="${story.id}" class="${story.id === doc.id ? "on" : ""}">
            <div>
              <span>${escapeHtml(story.title || "Untitled")}</span>
              <small>${escapeHtml(meta)}</small>
              <span class="cover-bar" style="--pct:${pct}%"><i></i></span>
            </div>
            <span class="lib-actions">
              <button type="button" data-copy="${story.id}" title="Duplicate">⧉</button>
              <button type="button" data-del="${story.id}" title="Delete">×</button>
            </span>
          </li>`;
          })
          .join("") || `<li class="muted">${q ? "No stories match." : "No stories on this host yet."}</li>`;
    } catch (err) {
      list.innerHTML = `<li class="muted">${escapeHtml(err.message)}</li>`;
    }
  }

  async function openStory(id) {
    if (!API.available) return;
    hideConflict();
    undoStack = [];
    const story = await API.get(id);
    doc = M.migrate(story);
    selectedBlock = doc.focusId || (doc.blocks[0] && doc.blocks[0].id);
    setHash(doc.id);
    persistLocal();
    collapseRail();
    render();
    renderLibrary();
    setStatus("Opened from this host");
  }

  async function duplicateStory(id) {
    const source = id || doc.id;
    let sourceTitle = doc.title;
    let titles = [doc.title];
    if (API.available) {
      const stories = await API.list();
      titles = stories.map((story) => story.title);
      const match = stories.find((story) => story.id === source);
      if (match) sourceTitle = match.title;
      const story = await API.copy(source, M.nextCopyTitle(sourceTitle, titles));
      await openStory(story.id);
      setStatus("Duplicated on this host");
      return;
    }
    const copy = M.migrate(JSON.parse(M.snapshot(doc)));
    copy.id = M.uid("doc");
    copy.title = M.nextCopyTitle(sourceTitle, titles);
    copy.revision = 0;
    await replaceDoc(copy, false);
  }

  function undo() {
    const raw = undoStack.pop();
    if (!raw) {
      setStatus("Nothing to undo");
      return;
    }
    typingUndo = false;
    const revision = doc.revision;
    doc = M.migrate(JSON.parse(raw));
    doc.revision = revision;
    selectedBlock = doc.focusId || selectedBlock;
    persist();
    render();
  }

  async function shareLink() {
    const url = `${location.origin}/${location.pathname}#${doc.id}`.replace(/\/+#/, "/#");
    try {
      await navigator.clipboard.writeText(url);
      setStatus("Link copied · same host, any Tailscale device");
    } catch (err) {
      prompt("Copy this story link", url);
    }
  }

  document.addEventListener("click", (ev) => {
    const skillOpen = ev.target.closest("[data-skill]");
    if (skillOpen) {
      toggleSkill(true);
      return;
    }
    const starter = ev.target.closest("[data-starter]");
    if (starter) {
      replaceDoc(M.starter(starter.dataset.starter), true);
      return;
    }
    const go = ev.target.closest("[data-go]");
    if (go) focusBlock(go.dataset.go, true);
    const copy = ev.target.closest("[data-copy]");
    if (copy) {
      ev.stopPropagation();
      duplicateStory(copy.dataset.copy);
      return;
    }
    const del = ev.target.closest("[data-del]");
    if (del) {
      ev.stopPropagation();
      if (confirm("Delete this story from the host?")) {
        API.remove(del.dataset.del).then(() => {
          if (del.dataset.del === doc.id) replaceDoc(M.emptyDoc(), true);
          else renderLibrary();
        });
      }
      return;
    }
    const open = ev.target.closest("[data-open]");
    if (open) openStory(open.dataset.open);
  });

  $("#mode-edit").addEventListener("click", () => setMode("edit"));
  $("#mode-present").addEventListener("click", () => setMode("present"));
  $("#btn-new").addEventListener("click", () => {
    if (isEmptyStory() || confirm("Start a new story on this host?")) {
      replaceDoc(M.emptyDoc(), true);
    }
  });
  $("#btn-export").addEventListener("click", exportDoc);
  $("#btn-open").addEventListener("click", () => $("#file-open").click());
  $("#btn-dup").addEventListener("click", () => duplicateStory(doc.id));
  $("#btn-undo").addEventListener("click", undo);
  $("#btn-theme").addEventListener("click", () => {
    pushUndo();
    doc.theme = M.nextTheme(doc.theme);
    applyTheme();
    persist();
  });
  $("#lib-search").addEventListener("input", () => renderLibrary());
  $("#rail-toggle").addEventListener("click", () => {
    document.body.classList.remove("rail-min");
  });
  $("#rail-hide").addEventListener("click", () => {
    document.body.classList.add("rail-min");
  });
  $$("[data-fold]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const card = btn.closest(".rail-card");
      const folded = card.classList.toggle("is-folded");
      btn.setAttribute("aria-expanded", folded ? "false" : "true");
    });
  });
  $("#conflict-later").addEventListener("click", () => {
    if (conflictStory) doc.revision = conflictStory.revision;
    hideConflict();
  });
  $("#conflict-reload").addEventListener("click", () => {
    if (!conflictStory) return;
    doc = M.migrate(conflictStory);
    hideConflict();
    persistLocal();
    render();
    setStatus("Reloaded the host copy");
  });
  $("#conflict-keep").addEventListener("click", () => {
    if (conflictStory) doc.revision = conflictStory.revision;
    hideConflict();
    persist();
  });
  $("#btn-share").addEventListener("click", shareLink);
  $("#btn-notes").addEventListener("click", () => {
    showNotes = !showNotes;
    $("#btn-notes").classList.toggle("on", showNotes);
    paintNotes();
  });
  $("#btn-full").addEventListener("click", () => {
    if (!document.fullscreenElement) document.documentElement.requestFullscreen().catch(() => {});
    else document.exitFullscreen();
  });
  function toggleKeys() {
    $("#keys").hidden = !$("#keys").hidden;
  }
  function toggleSkill(forceOpen) {
    const sheet = $("#skill");
    sheet.hidden = forceOpen === true ? false : !sheet.hidden;
    if (!sheet.hidden) $("#keys").hidden = true;
  }
  $("#btn-keys").addEventListener("click", toggleKeys);
  $("#btn-skill").addEventListener("click", () => toggleSkill());
  $("#keys-skill").addEventListener("click", () => toggleSkill(true));
  $("#skill-close").addEventListener("click", () => {
    $("#skill").hidden = true;
  });
  $("#skill").addEventListener("click", (ev) => {
    if (ev.target.id === "skill") $("#skill").hidden = true;
  });
  $("#skill-download").addEventListener("click", () => {
    setStatus("Skill downloaded · give it to your AI, then Open the .story.json");
  });
  $("#keys-close").addEventListener("click", () => {
    $("#keys").hidden = true;
  });
  $("#keys").addEventListener("click", (ev) => {
    if (ev.target.id === "keys") $("#keys").hidden = true;
  });
  $("#file-open").addEventListener("change", (ev) => {
    const file = ev.target.files && ev.target.files[0];
    if (file) importDoc(file);
    ev.target.value = "";
  });
  $$(".palette [data-insert]").forEach((btn) => {
    btn.addEventListener("click", () => insertBlock(btn.dataset.insert, selectedBlock));
  });
  $$("#slash [data-insert]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = slashAt;
      hideSlash();
      if (target) {
        const block = doc.blocks.find((b) => b.id === target);
        if (block && block.type === "paragraph" && !(block.text || "").trim()) {
          pushUndo();
          block.type = btn.dataset.insert;
          Object.assign(block, M.newBlock(btn.dataset.insert), { id: block.id });
          persist();
          render();
          return;
        }
      }
      insertBlock(btn.dataset.insert, target);
    });
  });
  $("#pop-hl").addEventListener("click", () => addMark("highlight"));
  $("#pop-seq").addEventListener("click", () => addMark("sequence"));
  $("#seq-add").addEventListener("click", () => addFrameRow());
  $("#seq-add-card").addEventListener("click", () => addFrameRow({ kind: "card" }));
  $("#seq-save").addEventListener("click", commitSequence);
  $("#seq-cancel").addEventListener("click", () => {
    $("#seq-modal").hidden = true;
  });
  $("#lb-prev").addEventListener("click", () => moveLightbox(-1));
  $("#lb-next").addEventListener("click", () => moveLightbox(1));
  $("#lb-full").addEventListener("click", () => toggleLightboxFullscreen());
  $("#lb-close").addEventListener("click", closeLightbox);
  document.addEventListener("fullscreenchange", syncLightboxFullscreenUi);
  document.addEventListener("webkitfullscreenchange", syncLightboxFullscreenUi);

  document.addEventListener("keydown", (ev) => {
    const typing = /INPUT|TEXTAREA/.test((ev.target && ev.target.tagName) || "") || ev.target.isContentEditable;
    if (!$("#keys").hidden && ev.key === "Escape") {
      $("#keys").hidden = true;
      return;
    }
    if (!$("#skill").hidden && ev.key === "Escape") {
      $("#skill").hidden = true;
      return;
    }
    if (!typing && ev.key === "?" && $("#lightbox").hidden) {
      ev.preventDefault();
      toggleKeys();
      return;
    }
    if (!typing && ev.key === "[" && doc.mode === "edit") {
      ev.preventDefault();
      document.body.classList.toggle("rail-min");
      return;
    }
    if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "z") {
      ev.preventDefault();
      undo();
      return;
    }
    if (ev.altKey && (ev.key === "ArrowUp" || ev.key === "ArrowDown") && doc.mode === "edit") {
      ev.preventDefault();
      pushUndo();
      if (M.moveBlock(doc, selectedBlock, ev.key === "ArrowUp" ? -1 : 1)) {
        persist();
        render();
      }
      return;
    }
    if (!$("#lightbox").hidden) {
      if (ev.key === "ArrowRight") moveLightbox(1);
      if (ev.key === "ArrowLeft") moveLightbox(-1);
      if (!typing && ev.key.toLowerCase() === "f") {
        ev.preventDefault();
        toggleLightboxFullscreen();
        return;
      }
      if (ev.key === "Escape") {
        if (lightboxIsFs()) {
          ev.preventDefault();
          toggleLightboxFullscreen();
          return;
        }
        closeLightbox();
      }
      return;
    }
    if (doc.mode === "present" && !typing) {
      if (ev.key === "ArrowDown" || ev.key === "j" || ev.key === "n") {
        ev.preventDefault();
        stepFocus(1);
      }
      if (ev.key === "ArrowUp" || ev.key === "k" || ev.key === "p") {
        ev.preventDefault();
        stepFocus(-1);
      }
      if (ev.key === "Escape") setMode("edit");
    }
  });

  const lb = $("#lightbox");
  lb.addEventListener("touchstart", (ev) => {
    swipeX = ev.changedTouches[0].clientX;
  }, { passive: true });
  lb.addEventListener("touchend", (ev) => {
    const dx = ev.changedTouches[0].clientX - swipeX;
    if (dx > 50) moveLightbox(-1);
    if (dx < -50) moveLightbox(1);
  }, { passive: true });

  document.addEventListener("selectionchange", () => {
    const sel = window.getSelection();
    if (!sel || sel.isCollapsed) hidePop();
  });

  async function boot() {
    await API.probe();
    $("#host-dot").classList.toggle("on", API.available);
    $("#host-dot").title = API.available ? "Host store is on" : "Host store offline";
    let loaded = null;
    let fromHost = false;
    const want = hashId() || API.remembered();
    if (API.available && want) {
      try {
        loaded = await API.get(want);
        fromHost = Boolean(loaded);
      } catch (err) {
        loaded = null;
      }
    }
    if (!loaded && API.available) {
      const stories = await API.list();
      if (stories[0]) {
        try {
          loaded = await API.get(stories[0].id);
          fromHost = Boolean(loaded);
        } catch (err) {
          loaded = null;
        }
      }
    }
    if (!loaded) loaded = loadLocal();
    doc = M.migrate(loaded);
    selectedBlock = doc.focusId || (doc.blocks[0] && doc.blocks[0].id);
    setHash(doc.id);
    if (API.available && !fromHost) {
      try {
        await API.put(doc);
      } catch (err) {
        try {
          doc = M.migrate(await API.create(doc));
        } catch (createErr) {
          console.warn(createErr);
        }
      }
    }
    persistLocal();
    render();
    renderLibrary();
    setStatus(API.available ? "Host store ready · devices share this talk" : "Ready · this browser only");
    window.setTimeout(() => document.body.classList.remove("is-boot"), 800);
  }

  boot();
})();
