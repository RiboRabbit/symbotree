# Story Canvas

A storytelling document on an empty canvas. Built for dev ↔ QA feature
walkthroughs and for engineering students who need to *show* a sequence,
not flip slides.

This is an **external app**. It sits next to `apps/loan-id-resolver` and
is not part of Symbotree product CI.

## Use it right now

Open the app — a standalone window opens. No Docker. No npm. No login.

**Windows (usual):** unzip `StoryCanvas-windows.zip`, then double-click `StoryCanvas.exe`.

| What you have | What to open |
|---|---|
| Shared Windows zip | Unzip, then double-click `StoryCanvas.exe` |
| This source folder on Windows | `build_desktop.bat` to make the exe, or `Launch Story Canvas.bat` |
| This source folder on a Mac | Double-click `Launch Story Canvas.command` |
| This source folder on Linux | Double-click `story-canvas.desktop`, or run `python3 desktop.py` |

Chrome or Edge opens a chrome-less app window (`--app`). Firefox / Safari get a normal tab. Close the small status panel to quit.

Talks live on this machine, not inside the exe, so replacing the app does not wipe them:

| OS | Stories folder |
|---|---|
| Windows | `%APPDATA%\StoryCanvas` |
| macOS | `~/Library/Application Support/StoryCanvas` |
| Linux | `~/.local/share/story-canvas` |
| Source / `python3 serve.py` | `apps/story-canvas/data/` |

The status panel has **Stories folder**.

## Build a standalone app

PyInstaller cannot cross-compile. Run the script on the OS you want to ship.

```bash
cd apps/story-canvas
./build_desktop.sh          # macOS or Linux → dist/StoryCanvas-macos.zip or -linux.zip
# Windows:
build_desktop.bat           # → dist\StoryCanvas-windows.zip
```

Each zip is a folder you can copy: `StoryCanvas.exe` on Windows, `Story Canvas.app` on a Mac build, `StoryCanvas` on Linux. Recipients do not install Python.

Linux builders need `python3-tk` so the status panel is bundled (`sudo apt-get install python3-tk`). Official Windows and macOS Python already include Tk.

This is the same shape as Loan ID Resolver: a local stdlib host inside a PyInstaller onedir. The modern bits are a chrome-less Chrome/Edge `--app` window, a macOS `.app` bundle, platform user-data for talks, and a multi-size icon (ico / icns / png). Electron and Tauri would rebuild the host in Node; they are not a better fit here.

From source without building:

```bash
python3 desktop.py
# or
python3 serve.py
```

Opens [http://127.0.0.1:8765](http://127.0.0.1:8765). `serve.py` is the host only (browser tab, Tailscale bind). `desktop.py` is the product.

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
| Play the sequence | Click the marked word; `←` `→` move; **Full** or `f` fills the screen; `Esc` leaves full screen, then closes |
| Present | **Present** in the header. Tick checklist items as you cover them |
| Glance | Coverage ring: covered / remaining |
| Keep it | **Export**. **Open** restores the same file |

Read `PLAN.md` for workflows and `schema/v1.md` for the persistence contract.
