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

    root.title("Loan ID Resolver")
    apply_window_icon(root)
    root.resizable(False, False)
    frame = tk.Frame(root, padx=24, pady=18)
    frame.pack()
    tk.Label(frame, text="Loan ID Resolver is running", font=("Helvetica", 14, "bold")).pack(
        anchor="w"
    )
    tk.Label(frame, text=url, fg="#1d4ed8").pack(anchor="w", pady=(4, 10))
    tk.Label(
        frame,
        text="The browser should already be open.\nClose this window to stop the app.",
        justify="left",
    ).pack(anchor="w")

    def reopen() -> None:
        open_browser(url)

    tk.Button(frame, text="Open browser", command=reopen).pack(anchor="w", pady=(12, 0))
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
