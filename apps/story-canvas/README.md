# Story Canvas

A storytelling document on an empty canvas. Built for dev ↔ QA feature
walkthroughs and for engineering students who need to *show* a sequence,
not flip slides.

This is an **external app**. It sits next to `apps/loan-id-resolver` and
is not part of Symbotree product CI.

## Setup

```bash
cd apps/story-canvas
python3 serve.py
```

Opens [http://127.0.0.1:8765](http://127.0.0.1:8765).
You can also open `index.html` in a browser.

No npm. No Docker. No login. The document autosaves in this browser
and exports as one `.story.json` file.

## Core actions

| Want | Do |
|---|---|
| Name the story | Click the title on the empty page |
| Add a block | Insert bar, or type `/` in an empty paragraph |
| Attach pictures to a word | Select the word → **Image sequence** |
| Play the sequence | Click the marked word; `←` `→` move; `Esc` closes |
| Present | **Present** in the header. Tick checklist items as you cover them |
| Glance | Coverage ring: covered / remaining |
| Keep it | **Export**. **Open** restores the same file |

Read `PLAN.md` for workflows and `schema/v1.md` for the persistence contract.
