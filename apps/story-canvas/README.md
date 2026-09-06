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

No npm. No Docker. No login.

The host stores stories under `data/` so every Tailscale device sees
the same talk. The browser still keeps a local cache. Export remains
one `.story.json` file.

On this host after `serve.py` is up:

- Stories: create, open, duplicate, delete, and search in the left rail
- Images: uploaded to `/media/<story>/…` (not stuffed into localStorage)
- Share: copies `…/#doc_…` for the same host
- Present: `j` / `n` / ↓ next beat, `k` / `p` / ↑ previous, swipe the lightbox
- Notes: per-block speaker notes, shown with **Notes** in Present
- Revisions: two devices editing the same talk get a reload/keep banner
- Import: **Open file** writes a new story onto the host
- Reorder: hover a block → ↑ ↓, or `Alt+↑` / `Alt+↓`. **Undo** or `Ctrl+Z`
- Board: **Board** or `[` hides the left rail. **?** shows keys
- Present: rail recedes; a HUD shows beat and coverage; notes sit on the stage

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
