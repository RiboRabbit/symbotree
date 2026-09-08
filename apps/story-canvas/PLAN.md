# Story Canvas — product plan (MVP)

External presentation app. Lives next to `apps/loan-id-resolver`.
Not part of the Symbotree crate/Python CI surface.

## Who it is for

- A developer walking QA through a feature
- A QA engineer walking a developer through findings
- An engineering student presenting a design, lab, or viva

The job is not “another slide deck.” The job is a **storytelling document on a stage**: one page the presenter talks through, with words that open picture sequences when the audience needs to *see* it.

## Design thesis

Best supporting references (what we take, what we refuse):

| Take from | Why |
|---|---|
| Notion / paper docs | Titles, bullets, callouts, slash-insert. The canvas *is* the document. |
| Keynote presenter | Present vs edit. Large type. Keyboard-first. Glance metrics. |
| Apple Photos / lightbox | Click a word → sequence. Arrow keys. Caption. Counter. |
| Figma comments | Select a span, attach evidence. The mark stays on the word. |
| TED stage lighting | Dark theater, one lit page. Simple chrome, strong paper. |

Refuse PowerPoint slide grids, refuse infinite free-form artboards (Figma), refuse video-first tools (Pitch). Those fight “empty canvas first, then write.”

**Look:** charcoal stage, warm paper, copper accent, serif story type, sans chrome. Motion is short (180–240ms). Highlights pulse once when a sequence opens.

## Core mechanism (standardize first)

The product is one versioned JSON document. UI is a renderer of that document.
Persistence is the contract. If the file round-trips, the app is honest.

```
story-canvas / v1
  id, title, createdAt, updatedAt
  mode: edit | present
  blocks[]          ← the document
  sequences[]       ← image stories hung on words
  coverage.checked[]← points already walked
```

Rules:

1. Field names never rename without a `version` bump and a `migrate()`.
2. Autosave writes the same shape as **Export**. Import replaces the store.
3. Images live on the host at `/media/<story>/…` (fallback: `data:` URLs if the host API is down).
4. A word sequence is a **mark** (`start`/`end` on a block) + a **sequence** id.
5. Coverage is derived: checklist items + any block flagged `coverable`.
6. Edit mode mutates the document. Present mode only mutates `coverage` and `mode`.

See `schema/v1.md`.

## MVP feature set

1. Empty canvas first — title placeholder, one hint, three starter intents.
2. Insert document elements: title, subtitle, paragraph, bullets, numbered, checklist, dropdown/reveal, callout, metric, divider.
3. Type in place. Slash (`/`) or the insert bar.
4. Select any word(s) → Highlight or **Image sequence** (named frames: “img one”, “img two”).
5. Click a marked word → lightbox. `←` `→` move frames. **Full** or `f` fills the screen. `Esc` leaves full screen, then closes.
6. Present mode: chrome recedes, type grows, checklist ticks coverage.
7. Glance bar: points covered / remaining / percent.
8. New, Open (`.story.json`), Export, Sample, Reset.
9. Autosave to `localStorage` under `story-canvas.v1`.

Out of MVP (later): multi-page boards, video frames, PDF export, live collaboration.

Now on the host: copy, import, revision conflicts, media list/delete.
Now on the canvas: block reorder, undo, library search, theme cycle, present beat counter.

## User workflows

### W0 — First open (empty stage)

1. User opens the app. Paper is blank except “Name this story…”.
2. They pick a starter (Feature walkthrough / QA findings / Lecture) **or** type a title.
3. Insert bar and `/` are the only setup. No account, no project wizard.

### W1 — Author a feature walkthrough (dev → QA)

1. Title the story (`Retry on 429`).
2. Add a subtitle for the audience.
3. Drop 2–3 **metric** tiles (acceptance count, risk, ETA).
4. Write the change in bullets.
5. Select the word `timeline` → attach three frames (request / 429 / success).
6. Add a **checklist** of what QA must verify.
7. Add a **dropdown** for edge cases so the page stays short.
8. Export `.story.json` and send it, or present from the same machine.

### W2 — Present

1. Click **Present**.
2. Talk down the page. Tick checklist items as they are covered.
3. Click a sequence word when the audience needs the picture.
4. Arrow through frames. Esc back to the page.
5. Glance bar shows remaining points.

### W3 — QA → dev findings

1. Starter: QA findings.
2. Callout for severity.
3. Checklist of failures.
4. Select the failing control name → attach repro screenshots as a sequence.
5. Present to the developer. Coverage = findings walked.

### W4 — Student lecture / viva

1. Starter: Lecture notes.
2. Titles + bullets + one metric (formula, result).
3. Select the key term → attach diagram frames.
4. Present. Coverage = learning points ticked.

### W5 — Persistence

1. Autosave after every edit (debounced).
2. Export is the portable source of truth.
3. Open replaces the current document after confirm if dirty.
4. Reset returns to the empty canvas (sample is opt-in).

## Screen map

```
┌ header: brand · Edit|Present · New Open Export · coverage ring ─┐
│ insert: Title  Sub  Text  •  1.  ✓  ▾  !  #  ―                 │
├────────────┬────────────────────────────────────────────────────┤
│ Outline    │                                                    │
│ · blocks   │              PAPER (the canvas)                    │
│            │                                                    │
│ Glance     │   selection popover: Highlight · Sequence          │
│ 3/8  38%   │                                                    │
└────────────┴────────────────────────────────────────────────────┘
 lightbox: [←]  img two  [→]   2 / 3   Full   Esc
```

## Easy setup

```bash
cd apps/story-canvas
python3 serve.py
# opens http://127.0.0.1:8765
```

Or open `index.html` directly. No npm, no Docker, no credentials.

## CI

This tree is not a Cargo/Python workspace member. Commits should use `[skip ci]`
so CircleCI (the live gate) does not spend credits on an external app.
GitHub Actions CI is already `workflow_dispatch` only and path-filters ignore `apps/`.
