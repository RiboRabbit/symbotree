#!/usr/bin/env python3
"""Double-click entry for Loan ID Resolver.

Starts the local UI (if it is not already running), opens a lightweight
browser (Firefox first), and keeps a small status window open so closing
it stops the app.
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

DEFAULT_HOST = "127.0.0.1"
DEFAULT_PORT = 8501
HEALTH_TIMEOUT_S = 20.0
STARTUP_LOG_NAME = "loan-id-resolver-startup.log"


def app_home() -> Path:
    if getattr(sys, "frozen", False):
        return Path(sys.executable).resolve().parent
    return Path(__file__).resolve().parent


def resource_root() -> Path:
    """Bundled assets (`sys._MEIPASS`) or the source folder."""
    meipass = getattr(sys, "_MEIPASS", None)
    if getattr(sys, "frozen", False) and meipass:
        return Path(meipass)
    return Path(__file__).resolve().parent


def window_icon_paths() -> tuple[Path, Path]:
    root = resource_root()
    return root / "app.ico", root / "static" / "app-icon.png"


def apply_window_icon(root: object) -> None:
    """Set the status-window icon. Missing assets or Tk backends are ignored."""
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
            root._loan_icon = img  # type: ignore[attr-defined]
    except Exception:
        pass


def startup_log_path() -> Path:
    return app_home() / STARTUP_LOG_NAME


def write_startup_log(text: str) -> Path:
    path = startup_log_path()
    path.write_text(text, encoding="utf-8")
    return path


def _ensure_stdio() -> None:
    """Windowed PyInstaller leaves stdout/stderr as None. uvicorn then crashes."""
    if sys.stdout is None:
        sys.stdout = open(os.devnull, "w", encoding="utf-8", errors="replace")
    if sys.stderr is None:
        sys.stderr = open(os.devnull, "w", encoding="utf-8", errors="replace")


def show_fatal(message: str, *, title: str = "Loan ID Resolver") -> None:
    """Windowed exe has no console — surface the reason it did not open."""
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


LIGHT_BROWSERS = (
    "firefox",
    "firefox-esr",
    "midori",
    "epiphany",
    "gnome-www-browser",
)


def _browser_is_heavy(path: str) -> bool:
    name = os.path.basename(os.path.realpath(path)).lower()
    return "chrom" in name


def pick_light_browser() -> str:
    """Prefer Firefox / Midori / Epiphany. Chromium is last-resort only."""
    forced = (os.environ.get("LOAN_ID_RESOLVER_BROWSER") or "").strip()
    if forced:
        return forced
    for name in LIGHT_BROWSERS:
        path = shutil.which(name)
        if path and not _browser_is_heavy(path):
            return path
    return ""


def _default_opener(url: str) -> object:
    path = pick_light_browser()
    if path:
        popen_kw: dict = {
            "stdout": subprocess.DEVNULL,
            "stderr": subprocess.DEVNULL,
        }
        if sys.platform == "win32":
            popen_kw["creationflags"] = getattr(subprocess, "DETACHED_PROCESS", 0)
        else:
            popen_kw["start_new_session"] = True
        return subprocess.Popen([path, url], **popen_kw)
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


def start_server(host: str, port: int) -> None:
    _ensure_stdio()
    import uvicorn
    from app import app

    # DefaultFormatter calls sys.stdout.isatty(); that is None in a windowed exe.
    run_kw: dict = {"host": host, "port": port, "log_level": "info"}
    if getattr(sys, "frozen", False):
        run_kw["log_config"] = None
        run_kw["access_log"] = False
        run_kw["use_colors"] = False
    uvicorn.run(app, **run_kw)


def start_server_logged(host: str, port: int, errors: list[str]) -> None:
    try:
        start_server(host, port)
    except Exception:
        text = traceback.format_exc()
        errors.append(text)
        write_startup_log(text)


STATUS_PALETTE = {
    "navy": "#0b1f33",
    "navy_deep": "#071525",
    "navy_2": "#16324d",
    "mark": "#2563eb",
    "mark_top": "#60a5fa",
    "meta": "#93c5fd",
    "ink": "#0f172a",
    "muted": "#64748b",
    "bg": "#f4f6f9",
    "card": "#ffffff",
    "line": "#e2e8f0",
    "primary": "#1d4ed8",
    "primary_hover": "#1e40af",
    "primary_pressed": "#1e3a8a",
    "ok": "#bbf7d0",
    "ok_fill": "#166534",
    "white": "#ffffff",
}


def ui_font(size: int, weight: str = "normal") -> tuple:
    family = "Segoe UI" if sys.platform == "win32" else "Helvetica"
    if weight == "normal":
        return (family, size)
    return (family, size, weight)


def apply_status_theme(style: object) -> None:
    """Flat clam theme using the same navy / primary tokens as the web appbar."""
    p = STATUS_PALETTE
    try:
        style.theme_use("clam")  # type: ignore[attr-defined]
    except Exception:
        pass
    style.configure("Status.TFrame", background=p["bg"])  # type: ignore[attr-defined]
    style.configure("Card.TFrame", background=p["card"])  # type: ignore[attr-defined]
    style.configure(  # type: ignore[attr-defined]
        "Heading.TLabel",
        background=p["card"],
        foreground=p["ink"],
        font=ui_font(13, "bold"),
    )
    style.configure(  # type: ignore[attr-defined]
        "Body.TLabel",
        background=p["card"],
        foreground=p["muted"],
        font=ui_font(10),
    )
    style.configure(  # type: ignore[attr-defined]
        "Url.TLabel",
        background=p["card"],
        foreground=p["primary"],
        font=ui_font(10),
    )
    style.configure(  # type: ignore[attr-defined]
        "Primary.TButton",
        background=p["primary"],
        foreground=p["white"],
        bordercolor=p["primary"],
        darkcolor=p["primary"],
        lightcolor=p["primary"],
        focusthickness=0,
        focuscolor=p["primary"],
        padding=(16, 8),
        font=ui_font(10, "bold"),
    )
    style.map(  # type: ignore[attr-defined]
        "Primary.TButton",
        background=[("pressed", p["primary_pressed"]), ("active", p["primary_hover"])],
        foreground=[("disabled", "#94a3b8"), ("pressed", p["white"]), ("active", p["white"])],
        bordercolor=[("active", p["primary_hover"]), ("pressed", p["primary_pressed"])],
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

    mark = resource_root() / "static" / "app-icon-32.png"
    if mark.is_file():
        try:
            img = tk.PhotoImage(file=str(mark))
            lab = tk.Label(parent, image=img, bg=bg, bd=0, highlightthickness=0)
            lab.image = img
            return lab
        except Exception:
            pass
    canvas = tk.Canvas(parent, width=32, height=32, bg=bg, highlightthickness=0, bd=0)
    _rounded_rect(canvas, 1, 1, 31, 31, 8, fill=STATUS_PALETTE["mark"], outline=STATUS_PALETTE["mark_top"])
    canvas.create_text(16, 17, text="ID", fill=STATUS_PALETTE["white"], font=ui_font(8, "bold"))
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

    paint(p["primary"])
    canvas.bind("<Enter>", lambda _e: paint(p["primary_hover"]))
    canvas.bind("<Leave>", lambda _e: paint(p["primary"]))
    canvas.bind("<ButtonPress-1>", lambda _e: paint(p["primary_pressed"]))
    canvas.bind("<ButtonRelease-1>", lambda _e: (paint(p["primary_hover"]), command()))
    return canvas


def build_status_chrome(root: object, url: str) -> None:
    """Paint the status window. Does not start the event loop."""
    import tkinter as tk
    from tkinter import ttk

    p = STATUS_PALETTE
    apply_window_icon(root)
    apply_status_theme(ttk.Style(root))
    root.title("Loan ID Resolver")  # type: ignore[attr-defined]
    root.configure(bg=p["navy_deep"])  # type: ignore[attr-defined]
    root.resizable(False, False)  # type: ignore[attr-defined]

    header = tk.Frame(root, bg=p["navy"], padx=16, pady=12)
    header.pack(fill="x")
    _header_mark(header, p["navy"]).pack(side="left")
    brand = tk.Frame(header, bg=p["navy"])
    brand.pack(side="left", padx=12)
    tk.Label(
        brand,
        text="Loan ID Resolver",
        bg=p["navy"],
        fg=p["white"],
        font=ui_font(12, "bold"),
    ).pack(anchor="w")
    tk.Label(
        brand,
        text="ENTERPRISE DATA SERVICES",
        bg=p["navy"],
        fg=p["meta"],
        font=ui_font(7),
    ).pack(anchor="w")
    _live_pill(header, p["navy"]).pack(side="right")

    accent = tk.Frame(root, bg=p["mark"], height=2)
    accent.pack(fill="x")
    accent.pack_propagate(False)

    body = tk.Frame(root, bg=p["card"], padx=20, pady=16)
    body.pack(fill="both", expand=True)
    ttk.Label(body, text="Console is running", style="Heading.TLabel").pack(anchor="w")

    def reopen(_event: object = None) -> None:
        open_browser(url)

    url_chip = tk.Frame(body, bg="#eff6ff", padx=10, pady=5)
    url_chip.pack(anchor="w", pady=(8, 10))
    url_lab = tk.Label(
        url_chip,
        text=url,
        bg="#eff6ff",
        fg=p["primary"],
        font=ui_font(10),
        cursor="hand2",
    )
    url_lab.pack()
    url_lab.bind("<Button-1>", reopen)
    url_chip.bind("<Button-1>", reopen)
    ttk.Label(
        body,
        text="The browser should already be open.\nClose this window to stop the app.",
        style="Body.TLabel",
    ).pack(anchor="w")
    _primary_button(body, "Open browser", reopen, p["card"]).pack(anchor="w", pady=(14, 0))

    footer = tk.Frame(root, bg=p["bg"], padx=20, pady=8)
    footer.pack(fill="x")
    tk.Label(
        footer,
        text="Keep this window open while you work.",
        bg=p["bg"],
        fg=p["muted"],
        font=ui_font(8),
    ).pack(anchor="w")

    root.update_idletasks()  # type: ignore[attr-defined]
    width, height = 460, 264
    screen_w = int(root.winfo_screenwidth())  # type: ignore[attr-defined]
    screen_h = int(root.winfo_screenheight())  # type: ignore[attr-defined]
    x = max(0, (screen_w - width) // 2)
    y = max(0, (screen_h - height) // 3)
    root.geometry(f"{width}x{height}+{x}+{y}")  # type: ignore[attr-defined]


def show_status_window(url: str) -> bool:
    """Blocking status window. Returns False when a GUI is not available."""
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
    from loan_id_resolver import load_env_files

    load_env_files()
    host = os.environ.get("HOST", DEFAULT_HOST)
    port = int(os.environ.get("PORT", str(DEFAULT_PORT)))
    url = browse_url(host, port)

    already = health_ok(url)
    if not already:
        errors: list[str] = []
        worker = threading.Thread(
            target=start_server_logged, args=(host, port, errors), daemon=True
        )
        worker.start()
        if not wait_until_healthy(url):
            detail = errors[0] if errors else f"Server did not become ready at {url}"
            write_startup_log(detail)
            show_fatal(
                "The app did not start.\n\n"
                "Run LoanIDResolver.exe from inside the unzipped "
                "LoanIDResolver folder (not a copied .exe alone).\n\n"
                f"{detail[-900:]}"
            )
            return 1

    try:
        open_browser(url)
    except Exception:
        write_startup_log(traceback.format_exc())
    if os.environ.get("LOAN_ID_RESOLVER_ONCE"):
        return 0
    if not show_status_window(url):
        print(f"Loan ID Resolver is running at {url}")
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
