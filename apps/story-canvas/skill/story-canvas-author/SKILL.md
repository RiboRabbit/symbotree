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

```json
{
  "kind": "card",
  "title": "Same key",
  "body": "Request → wait → retry. Same body.",
  "mark": "loop",
  "svg": "",
  "caption": "Say this if they ask why a new key double-charges."
}
```

`mark` is one of `to` `from` `both` `loop` `up` `down` `ok` `warn` `same` `add` `break`. `svg` is optional inline `<svg>…</svg>` — no scripts. Picture `src` must be `/media/<docId>/…` or `data:image/…`. If they have no pictures, write cards instead of inventing image URLs.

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
