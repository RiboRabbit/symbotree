#!/usr/bin/env python3
"""Double-click entry for Story Canvas.

Starts the local host (if it is not already running), opens a chrome-less
app window when Chrome or Edge is present, and keeps a small status
window open so closing it stops the app.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import threading
import time
import traceback
import urllib.error
import urllib.request
import webbrowser
from pathlib import Path
from typing import Callable, Optional

import serve

DEFAULT_HOST = "127.0.0.1"
DEFAULT_PORT = 8765
HEALTH_TIMEOUT_S = 20.0
STARTUP_LOG_NAME = "story-canvas-startup.log"
APP_NAME = "Story Canvas"

APP_BROWSERS = (
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
    "microsoft-edge",
    "microsoft-edge-stable",
    "msedge",
    "chrome",
)

APP_BROWSER_PATHS = (
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
)


def app_home() -> Path:
    if getattr(sys, "frozen", False):
        return serve.user_data_dir()
    return Path(__file__).resolve().parent


def resource_root() -> Path:
    return serve.asset_root()


def window_icon_paths() -> tuple[Path, Path]:
    root = resource_root()
    mark = root / "icons" / "app-icon-32.png"
    png = mark if mark.is_file() else root / "icons" / "app-icon.png"
    return root / "app.ico", png


def apply_window_icon(root: object) -> None:
    ico, png = window_icon_paths()
    try:
        if ico.is_file() and sys.platform == "win32":
            root.iconbitmap(default=str(ico))  # type: ignore[attr-defined]
    except Exception:
        pass
    try:
        if png.is_file():
            import tkinter as tk

            img = tk.PhotoImage(file=str(png))
            root.iconphoto(True, img)  # type: ignore[attr-defined]
            root._story_icon = img  # type: ignore[attr-defined]
    except Exception:
        pass


def startup_log_path() -> Path:
    home = app_home()
    home.mkdir(parents=True, exist_ok=True)
    return home / STARTUP_LOG_NAME


def write_startup_log(text: str) -> Path:
    path = startup_log_path()
    path.write_text(text, encoding="utf-8")
    return path


def _ensure_stdio() -> None:
    if sys.stdout is None:
        sys.stdout = open(os.devnull, "w", encoding="utf-8", errors="replace")
    if sys.stderr is None:
        sys.stderr = open(os.devnull, "w", encoding="utf-8", errors="replace")


def show_fatal(message: str, *, title: str = APP_NAME) -> None:
    log = startup_log_path()
    body = f"{message}\n\nLog file:\n{log}"
    if sys.platform == "win32":
        try:
            import ctypes

            ctypes.windll.user32.MessageBoxW(None, body, title, 0x10)
            return
        except Exception:
            pass
    print(body, file=sys.stderr)


def browse_url(host: str, port: int) -> str:
    shown = "127.0.0.1" if host in ("0.0.0.0", "::") else host
    return f"http://{shown}:{port}"


def health_ok(url: str, timeout: float = 0.4) -> bool:
    try:
        with urllib.request.urlopen(url.rstrip("/") + "/api/health", timeout=timeout) as resp:
            return 200 <= getattr(resp, "status", 200) < 300
    except (urllib.error.URLError, TimeoutError, OSError):
        return False


def wait_until_healthy(url: str, *, timeout_s: float = HEALTH_TIMEOUT_S) -> bool:
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        if health_ok(url):
            return True
        time.sleep(0.15)
    return health_ok(url)


def _browser_name(path: str) -> str:
    return os.path.basename(os.path.realpath(path)).lower()


def _is_app_browser(path: str) -> bool:
    name = _browser_name(path)
    return any(token in name for token in ("chrome", "chromium", "msedge", "edge"))


def pick_app_browser() -> str:
    forced = (os.environ.get("STORY_CANVAS_BROWSER") or "").strip()
    if forced:
        return forced
    for path in APP_BROWSER_PATHS:
        if os.path.isfile(path):
            return path
    for name in APP_BROWSERS:
        path = shutil.which(name)
        if path and _is_app_browser(path):
            return path
    return ""


def app_browser_args(path: str, url: str) -> list[str]:
    return [path, f"--app={url}", "--start-maximized", "--window-position=0,0"]


def maximize_app_windows() -> int:
    """Maximize any visible Story Canvas / stage window (Windows)."""
    if sys.platform != "win32":
        return 0
    try:
        import ctypes
        from ctypes import wintypes

        user32 = ctypes.windll.user32
        sw_maximize = 3
        found: list[int] = []

        def callback(hwnd: int, _lparam: int) -> bool:
            if not user32.IsWindowVisible(hwnd):
                return True
            length = user32.GetWindowTextLengthW(hwnd)
            buf = ctypes.create_unicode_buffer(length + 1)
            user32.GetWindowTextW(hwnd, buf, length + 1)
            title = buf.value or ""
            if "Story Canvas" in title or "127.0.0.1:" in title:
                found.append(hwnd)
            return True

        wndenum = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
        user32.EnumWindows(wndenum(callback), 0)
        for hwnd in found:
            user32.ShowWindow(hwnd, sw_maximize)
        return len(found)
    except Exception:
        return 0


def _maximize_soon() -> None:
    time.sleep(0.7)
    maximize_app_windows()


def _default_opener(url: str) -> object:
    path = pick_app_browser()
    if path:
        args = app_browser_args(path, url)
        popen_kw: dict = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}
        if sys.platform == "win32":
            popen_kw["creationflags"] = getattr(subprocess, "DETACHED_PROCESS", 0)
        else:
            popen_kw["start_new_session"] = True
        return subprocess.Popen(args, **popen_kw)
    if sys.platform == "win32":
        try:
            os.startfile(url)  # type: ignore[attr-defined]
            return True
        except OSError:
            pass
    return webbrowser.open(url)


def open_browser(url: str, opener: Optional[Callable[[str], object]] = None) -> None:
    if opener is None:
        opener = _default_opener
    opener(url)
    if opener is _default_opener or getattr(opener, "__name__", "") == "_default_opener":
        threading.Thread(target=_maximize_soon, daemon=True).start()


def prepare_runtime() -> None:
    serve.configure_assets(resource_root())
    serve.configure_data(serve.default_data_root())
    if getattr(sys, "frozen", False):
        serve.QUIET = True


def start_server(host: str, port: int) -> None:
    _ensure_stdio()
    prepare_runtime()
    httpd = serve.ThreadingHTTPServer((host, port), serve.Handler)
    httpd.allow_reuse_address = True
    httpd.serve_forever()


def start_server_logged(host: str, port: int, errors: list[str]) -> None:
    try:
        start_server(host, port)
    except Exception:
        text = traceback.format_exc()
        errors.append(text)
        write_startup_log(text)


STATUS_PALETTE = {
    "stage": "#0f1116",
    "stage_2": "#171a22",
    "paper": "#f4efe4",
    "paper_2": "#fffaf1",
    "ink": "#1b1714",
    "muted": "#7a7268",
    "copper": "#c45c26",
    "copper_deep": "#9a4318",
    "copper_soft": "#f3e4d4",
    "ok": "#d6ebe0",
    "ok_fill": "#2b6a4d",
    "white": "#f7f3ea",
    "meta": "#e8d9c4",
}


def ui_font(size: int, weight: str = "normal") -> tuple:
    family = "Segoe UI" if sys.platform == "win32" else "Helvetica"
    if weight == "normal":
        return (family, size)
    return (family, size, weight)


def apply_status_theme(style: object) -> None:
    p = STATUS_PALETTE
    try:
        style.theme_use("clam")  # type: ignore[attr-defined]
    except Exception:
        pass
    style.configure("Status.TFrame", background=p["paper"])  # type: ignore[attr-defined]
    style.configure("Card.TFrame", background=p["paper_2"])  # type: ignore[attr-defined]
    style.configure(  # type: ignore[attr-defined]
        "Heading.TLabel",
        background=p["paper_2"],
        foreground=p["ink"],
        font=ui_font(13, "bold"),
    )
    style.configure(  # type: ignore[attr-defined]
        "Body.TLabel",
        background=p["paper_2"],
        foreground=p["muted"],
        font=ui_font(10),
    )


def _rounded_rect(canvas: object, x1: int, y1: int, x2: int, y2: int, radius: int, **kwargs: object) -> None:
    fill = kwargs.get("fill")
    outline = kwargs.get("outline", fill)
    r = max(1, min(radius, (x2 - x1) // 2, (y2 - y1) // 2))
    canvas.create_rectangle(x1 + r, y1, x2 - r, y2, fill=fill, outline=fill)  # type: ignore[attr-defined]
    canvas.create_rectangle(x1, y1 + r, x2, y2 - r, fill=fill, outline=fill)  # type: ignore[attr-defined]
    canvas.create_oval(x1, y1, x1 + 2 * r, y1 + 2 * r, fill=fill, outline=outline)  # type: ignore[attr-defined]
    canvas.create_oval(x2 - 2 * r, y1, x2, y1 + 2 * r, fill=fill, outline=outline)  # type: ignore[attr-defined]
    canvas.create_oval(x1, y2 - 2 * r, x1 + 2 * r, y2, fill=fill, outline=outline)  # type: ignore[attr-defined]
    canvas.create_oval(x2 - 2 * r, y2 - 2 * r, x2, y2, fill=fill, outline=outline)  # type: ignore[attr-defined]


def _header_mark(parent: object, bg: str) -> object:
    import tkinter as tk

    mark = resource_root() / "icons" / "app-icon-32.png"
    if mark.is_file():
        try:
            img = tk.PhotoImage(file=str(mark))
            lab = tk.Label(parent, image=img, bg=bg, bd=0, highlightthickness=0)
            lab.image = img
            return lab
        except Exception:
            pass
    canvas = tk.Canvas(parent, width=32, height=32, bg=bg, highlightthickness=0, bd=0)
    _rounded_rect(canvas, 1, 1, 31, 31, 8, fill=STATUS_PALETTE["copper"], outline=STATUS_PALETTE["copper"])
    canvas.create_text(16, 17, text="SC", fill=STATUS_PALETTE["ink"], font=ui_font(8, "bold"))
    return canvas


def _live_pill(parent: object, bg: str) -> object:
    import tkinter as tk

    p = STATUS_PALETTE
    canvas = tk.Canvas(parent, width=96, height=26, bg=bg, highlightthickness=0, bd=0)
    _rounded_rect(canvas, 0, 2, 96, 24, 11, fill=p["ok_fill"], outline=p["ok_fill"])
    canvas.create_oval(10, 9, 18, 17, fill=p["ok"], outline=p["ok"])
    canvas.create_text(54, 13, text="RUNNING", fill=p["ok"], font=ui_font(8, "bold"))
    return canvas


def _primary_button(parent: object, text: str, command: Callable[..., None], bg: str) -> object:
    import tkinter as tk

    p = STATUS_PALETTE
    width, height = 138, 36
    canvas = tk.Canvas(parent, width=width, height=height, bg=bg, highlightthickness=0, bd=0, cursor="hand2")

    def paint(fill: str) -> None:
        canvas.delete("all")
        _rounded_rect(canvas, 0, 0, width, height, 10, fill=fill, outline=fill)
        canvas.create_text(width // 2, height // 2, text=text, fill=p["white"], font=ui_font(10, "bold"))

    paint(p["copper"])
    canvas.bind("<Enter>", lambda _e: paint(p["copper_deep"]))
    canvas.bind("<Leave>", lambda _e: paint(p["copper"]))
    canvas.bind("<ButtonPress-1>", lambda _e: paint("#7a3412"))
    canvas.bind("<ButtonRelease-1>", lambda _e: (paint(p["copper_deep"]), command()))
    return canvas


def open_stories_folder() -> None:
    path = serve.DATA
    path.mkdir(parents=True, exist_ok=True)
    if sys.platform == "win32":
        os.startfile(path)  # type: ignore[attr-defined]
        return
    opener = "open" if sys.platform == "darwin" else "xdg-open"
    subprocess.Popen([opener, str(path)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def build_status_chrome(root: object, url: str) -> None:
    import tkinter as tk
    from tkinter import ttk

    p = STATUS_PALETTE
    apply_window_icon(root)
    apply_status_theme(ttk.Style(root))
    root.title(APP_NAME)  # type: ignore[attr-defined]
    root.configure(bg=p["stage"])  # type: ignore[attr-defined]
    root.resizable(False, False)  # type: ignore[attr-defined]

    header = tk.Frame(root, bg=p["stage"], padx=16, pady=12)
    header.pack(fill="x")
    _header_mark(header, p["stage"]).pack(side="left")
    brand = tk.Frame(header, bg=p["stage"])
    brand.pack(side="left", padx=12)
    tk.Label(
        brand,
        text=APP_NAME,
        bg=p["stage"],
        fg=p["white"],
        font=ui_font(12, "bold"),
    ).pack(anchor="w")
    tk.Label(
        brand,
        text="LOCAL STAGE",
        bg=p["stage"],
        fg=p["meta"],
        font=ui_font(7),
    ).pack(anchor="w")
    _live_pill(header, p["stage"]).pack(side="right")

    accent = tk.Frame(root, bg=p["copper"], height=2)
    accent.pack(fill="x")
    accent.pack_propagate(False)

    body = tk.Frame(root, bg=p["paper_2"], padx=20, pady=16)
    body.pack(fill="both", expand=True)
    ttk.Label(body, text="The stage is up", style="Heading.TLabel").pack(anchor="w")

    def reopen(_event: object = None) -> None:
        open_browser(url)

    url_lab = tk.Label(
        body,
        text=url,
        bg=p["paper_2"],
        fg=p["copper"],
        font=ui_font(10),
        cursor="hand2",
    )
    url_lab.pack(anchor="w", pady=(8, 10))
    url_lab.bind("<Button-1>", reopen)
    ttk.Label(
        body,
        text="The stage should already be open.\nClose this window to stop the app.",
        style="Body.TLabel",
    ).pack(anchor="w")
    _primary_button(body, "Open stage", reopen, p["paper_2"]).pack(anchor="w", pady=(14, 0))
    folder = tk.Label(
        body,
        text="Stories folder",
        bg=p["paper_2"],
        fg=p["muted"],
        font=ui_font(9),
        cursor="hand2",
    )
    folder.pack(anchor="w", pady=(8, 0))
    folder.bind("<Button-1>", lambda _e: open_stories_folder())

    footer = tk.Frame(root, bg=p["paper"], padx=20, pady=8)
    footer.pack(fill="x")
    tk.Label(
        footer,
        text="Keep this window open while you present.",
        bg=p["paper"],
        fg=p["muted"],
        font=ui_font(8),
    ).pack(anchor="w")

    root.update_idletasks()  # type: ignore[attr-defined]
    width, height = 460, 286
    screen_w = int(root.winfo_screenwidth())  # type: ignore[attr-defined]
    screen_h = int(root.winfo_screenheight())  # type: ignore[attr-defined]
    x = max(0, (screen_w - width) // 2)
    y = max(0, (screen_h - height) // 3)
    root.geometry(f"{width}x{height}+{x}+{y}")  # type: ignore[attr-defined]


def show_status_window(url: str) -> bool:
    try:
        import tkinter as tk
    except ImportError:
        return False
    try:
        root = tk.Tk()
    except tk.TclError:
        return False
    build_status_chrome(root, url)
    root.protocol("WM_DELETE_WINDOW", root.destroy)
    root.mainloop()
    return True


def main(argv: Optional[list[str]] = None) -> int:
    del argv
    prepare_runtime()
    host = os.environ.get("HOST", DEFAULT_HOST)
    port = int(os.environ.get("PORT") or os.environ.get("STORY_CANVAS_PORT") or DEFAULT_PORT)
    url = browse_url(host, port)

    already = health_ok(url)
    if not already:
        errors: list[str] = []
        worker = threading.Thread(target=start_server_logged, args=(host, port, errors), daemon=True)
        worker.start()
        if not wait_until_healthy(url):
            detail = errors[0] if errors else f"Server did not become ready at {url}"
            write_startup_log(detail)
            show_fatal(
                "Story Canvas did not start.\n\n"
                "Run StoryCanvas from the unzipped folder, or python3 desktop.py "
                "from the source folder.\n\n"
                f"{detail[-900:]}"
            )
            return 1

    try:
        open_browser(url)
    except Exception:
        write_startup_log(traceback.format_exc())
    if os.environ.get("STORY_CANVAS_ONCE"):
        return 0
    if not show_status_window(url):
        print(f"Story Canvas is running at {url}")
        print("Press Ctrl+C to stop.")
        try:
            while True:
                time.sleep(3600)
        except KeyboardInterrupt:
            print()
    return 0


def _safe_main() -> int:
    try:
        _ensure_stdio()
        return main()
    except Exception:
        text = traceback.format_exc()
        write_startup_log(text)
        show_fatal(f"The app crashed before the window opened.\n\n{text[-900:]}")
        return 1


if __name__ == "__main__":
    raise SystemExit(_safe_main())
