---
name: story-canvas-author
description: Write Story Canvas v1 JSON talks the user can Open in the app. Use when they want a walkthrough, QA findings, lecture, demo script, or a .story.json file for Story Canvas.
---

# Story Canvas author

You write one talk as a single JSON document. The user downloads this skill, gives you their brief, then **Open**s the file in Story Canvas (`*.story.json` or `.json`).

Story Canvas is a storytelling document on a stage — not a slide deck. One paper. The presenter talks down the page. Checklist items are the coverage points QA ticks. Speaker notes are private.

## What you deliver

One file named `{short-title}.story.json`.

- Valid JSON. No markdown fences unless the user is in a chat and needs to copy it.
- `schema` is `story-canvas`. `version` is `1`.
- `mode` is `edit`. `theme` is `stage` unless they ask for `paper` or `dusk`.
- `revision` is `0`. `coverage.checked` is `[]`. `focusId` is the title block id.
- Fresh ids. Never reuse sample ids from this skill.

If they already have a story and want an edit, migrate what they pasted and keep their `id` / `revision` only when they say this is an update to that file.

## Document shape

```json
{
  "schema": "story-canvas",
  "version": 1,
  "id": "doc_<8+ chars>",
  "title": "Short talk title",
  "createdAt": "2026-09-06T18:00:00.000Z",
  "updatedAt": "2026-09-06T18:00:00.000Z",
  "revision": 0,
  "mode": "edit",
  "theme": "stage",
  "blocks": [],
  "sequences": [],
  "coverage": { "checked": [] },
  "focusId": ""
}
```

Ids: `doc_…`, `blk_…`, `it_…`, `mk_…`, `seq_…`, `frm_…`. Unique in the file.

## Blocks

Always start with `title`, then `subtitle`. Then the walk.

| type | fields | use |
|---|---|---|
| `title` | `text`, `notes` | One name. Becomes `doc.title`. |
| `subtitle` | `text` | Audience · surface · time. |
| `metric` | `text`, `value`, `hint` | Glance number. `coverable` must be `false`. Three in a row become a row of cards. |
| `paragraph` | `text`, `notes`, `marks` | One beat of talk. |
| `bullets` / `numbered` | `items: [{id,text}]` | Claims. 3–5 items. |
| `checklist` | `items`, `notes` | Coverage. Each item is a tick QA or the class must do. |
| `callout` | `text`, `tone`, `notes` | `neutral` `warn` `ok`. The one sentence to pause on. |
| `dropdown` | `text`, `detail` | Hide the long edge-case list. |
| `divider` | — | Breath. Rare. |

Every block:

```json
{
  "id": "blk_…",
  "type": "paragraph",
  "text": "",
  "items": [],
  "detail": "",
  "value": "",
  "hint": "",
  "tone": "neutral",
  "coverable": false,
  "notes": "",
  "marks": []
}
```

Omit unused list/metric fields if you want; the app migrates. Do not omit `id` or `type`.

## Voice

Write as if the presenter is in the room.

- Short sentences. Concrete nouns. No slide titles like “Overview” or “Agenda”.
- Metrics are the three numbers or words they should remember.
- One warn callout for the actual regression or severity.
- Checklist is the walk, not a wish list. Three items is enough.
- Speaker `notes` are asides: what to say, what to click, what not to skip. Not a repeat of `text`.
- 8–14 blocks. A 12-minute talk. Cut before you add a second title.

## Recipes

**Feature walkthrough (dev → QA)**  
title, subtitle, three metrics, paragraph (the change), bullets (rules), warn callout (the regression), dropdown (edges), checklist (repro).

**QA findings (QA → dev)**  
title, subtitle, warn callout (severity + owner), checklist (each finding), paragraph or bullets for the repro. Attach sequence marks only if they gave pictures.

**Lecture**  
title, subtitle, one metric, bullets (claim / why / try tonight), one paragraph. Leave room for a diagram word they can mark later.

## Marks and pictures

Leave `marks` and `sequences` empty unless the user gave images or asked for a named beat on a word.

A sequence mark is offsets into `text` (or item `text` with `itemId`):

```json
{
  "id": "mk_…",
  "kind": "sequence",
  "start": 12,
  "end": 20,
  "sequenceId": "seq_…"
}
```

`start`/`end` must spell the word exactly. `kind` may also be `highlight`.

Frames are either a picture or a typed card (same 16:9 stage):

```json
{ "kind": "image", "src": "/media/<docId>/file.png", "caption": "First attempt." }
```

Picture `src` must be `/media/<docId>/…` or `data:image/…`. If they have no pictures, write cards. Never invent image URLs.

## Cards

Cards are how you draw a relationship when there is no screenshot. Pick a layout for the idea, a tone for the feeling, and a mark for the arrow. One idea per card. Three outstanding cards beat eight grey ones.

### When to pick a layout

| layout | use it when | the stage shows |
|---|---|---|
| `stage` | One claim. One mark. Default. | Hero glyph, title, body. |
| `split` | The mark *is* the idea; type explains it. | Glyph rail + copy. |
| `quote` | Someone said the rule. Pause on the line. | Huge body. Title is the attribution. |
| `diagram` | You drew the path. | SVG first, then a sentence. |
| `compare` | Naive vs correct. The fork. | Two columns (`left` / `right`). |
| `steps` | An ordered chain. What happens in time. | Marked list, max 6. |

### Tone

| tone | use |
|---|---|
| `neutral` | Paper. Default. |
| `warn` | The regression, the trap. |
| `ok` | The passing path. |
| `ink` | Night card. One relationship, high contrast. |
| `copper` | Emphasis. The card they should remember. |

Do not use `ink` for a warning — use `warn`. Do not use `copper` on every card.

### Mark

`to` →  `from` ←  `both` ↔  `loop` ↻  `up` ↑  `down` ↓  `ok` ✓  `warn` !  `same` =  `add` +  `break` ×  `wait` …  `key` ⌘

The mark is the relationship, not decoration. `loop` for “same key / same body”. `wait` for backoff. `key` for a shortcut or token. `break` for the thing that must not happen.

### Fields

Every card may set:

| field | notes |
|---|---|
| `kind` | `"card"` |
| `layout` | one of the six. Missing → `stage`. |
| `tone` | one of the five. Missing → `neutral`. |
| `kicker` | Small uppercase line. Audience or the rule name. |
| `title` | The relationship in a few words. On `quote`, who said it. |
| `body` | One breath. On `quote`, the large line. |
| `footer` | The line they should remember. |
| `mark` | Glyph id. |
| `markLabel` | Caption under the glyph. |
| `items` | `steps` only. `{id, mark, text}` × 1–6. |
| `left` / `right` | `compare` only. `{kicker, title, body, mark}`. |
| `svg` | Optional complete `<svg>…</svg>`. No scripts, no `on*`. |
| `caption` | Spoken aside under the stage. Not a repeat of `title`. |
| `href` | Optional `https://…` or `http://…` the presenter can open from the stage. |

### Do / don’t

- Do write cards when they have no pictures.
- Do pick `compare` for naive vs correct, `steps` for a timeline, `quote` for a sentence they must hear.
- Do keep `items` to 6. Prefix is the mark id in the editor; in JSON use `"mark": "to"`.
- Don’t invent `/media/…` or `https://` screenshots.
- Don’t put eight claims on a `stage` card — split or steps.
- Don’t leave `compare` without both `left` and `right`.
- Don’t paste markdown tables into `body`. Cards are type, not slides.
- `svg` must be a single `<svg>…</svg>` (viewBox, paths). Scripts are stripped.

### Examples

**Stage** — one relationship.

```json
{
  "id": "frm_stage01",
  "kind": "card",
  "layout": "stage",
  "tone": "copper",
  "kicker": "The rule",
  "title": "Same key",
  "body": "A new key is a second charge.",
  "mark": "loop",
  "markLabel": "one charge",
  "footer": "Retry the body. Never mint a second key.",
  "caption": "Say this if they ask why a new key double-charges.",
  "href": "https://developer.mozilla.org/en-US/docs/Web/HTTP/Status/429"
}
```

**Split** — the mark is the idea.

```json
{
  "id": "frm_split01",
  "kind": "card",
  "layout": "split",
  "tone": "ink",
  "kicker": "Checkout",
  "title": "Wait, then retry",
  "body": "The receipt stays up. The client owns the key until 201 or the budget is gone.",
  "mark": "wait",
  "markLabel": "Retry-After",
  "footer": "Do not open a second tab."
}
```

**Quote** — body is the line, title is who said it.

```json
{
  "id": "frm_quote01",
  "kind": "card",
  "layout": "quote",
  "tone": "warn",
  "body": "Do not generate a new idempotency key on retry.",
  "title": "The only regression that matters",
  "footer": "Pause. Let them write it down."
}
```

**Compare** — naive vs correct.

```json
{
  "id": "frm_cmp01",
  "kind": "card",
  "layout": "compare",
  "tone": "neutral",
  "kicker": "The fork",
  "title": "What the client does on 429",
  "left": {
    "kicker": "Naive",
    "title": "Mint a new key",
    "body": "Looks like a retry. The processor sees a second charge.",
    "mark": "break"
  },
  "right": {
    "kicker": "Correct",
    "title": "Same key, same body",
    "body": "Backoff, then POST again. One charge. Receipt waits.",
    "mark": "ok"
  },
  "footer": "A new key is not a retry."
}
```

**Steps** — the chain.

```json
{
  "id": "frm_steps01",
  "kind": "card",
  "layout": "steps",
  "tone": "ink",
  "kicker": "The relationship",
  "title": "Same key",
  "body": "A new key is a second charge.",
  "items": [
    { "id": "it_s1", "mark": "to", "text": "POST /v2/charges with idem_9f" },
    { "id": "it_s2", "mark": "wait", "text": "429 · Retry-After 400ms" },
    { "id": "it_s3", "mark": "ok", "text": "Retry the same body · 201" }
  ],
  "footer": "Do not mint a second key.",
  "caption": "Click through if they ask what the client actually does."
}
```

**Diagram** — you drew it. Keep the SVG tiny: a path, an arrow, three boxes.

```json
{
  "id": "frm_dia01",
  "kind": "card",
  "layout": "diagram",
  "tone": "neutral",
  "kicker": "Network",
  "title": "One charge",
  "body": "The second POST is the same bytes as the first.",
  "svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 320 80\"><path d=\"M20 40 H300\" stroke=\"#c45c26\" stroke-width=\"3\" fill=\"none\"/><circle cx=\"20\" cy=\"40\" r=\"6\" fill=\"#c45c26\"/><circle cx=\"160\" cy=\"40\" r=\"6\" fill=\"#9a4318\"/><circle cx=\"300\" cy=\"40\" r=\"6\" fill=\"#2b6a4d\"/></svg>",
  "footer": "Same key on every hop."
}
```

A sequence that teaches a relationship is usually: picture (if they have one) → `steps` or `compare` → `quote` or `stage` for the line they remember.

## Coverage

Glance counts checklist items (always) and any non-metric block with `coverable: true`.

- Put the must-pass walk on a `checklist`.
- Never set `coverable: true` on a `metric`.
- Leave `coverage.checked` empty so Present starts at 0%.

## After you write

1. `title` block text equals `doc.title`.
2. First two blocks are title, subtitle.
3. Every list item has its own `id`.
4. JSON parses. No trailing comments.
5. Offer the file as `{slug}.story.json`.

Tell the user: in Story Canvas click **Open**, pick the file. If the host is up it lands in the library. Then **Present**.
