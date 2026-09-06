#!/usr/bin/env python3
"""Standalone desktop contract: icons, launchers, and the local app entry."""

from __future__ import annotations

import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))


class DesktopContractTests(unittest.TestCase):
    def test_launchers_and_build_scripts(self) -> None:
        self.assertTrue((ROOT / "desktop.py").is_file())
        self.assertTrue((ROOT / "build_desktop.bat").is_file())
        self.assertTrue((ROOT / "build_desktop.sh").is_file())
        self.assertTrue((ROOT / "story_canvas.spec").is_file())
        self.assertTrue((ROOT / "zip_share.py").is_file())
        self.assertTrue((ROOT / "Launch Story Canvas.bat").is_file())
        self.assertTrue((ROOT / "Launch Story Canvas.command").is_file())
        self.assertTrue((ROOT / "story-canvas.desktop").is_file())
        bat = (ROOT / "build_desktop.bat").read_text(encoding="utf-8")
        self.assertIn(r".venv\Scripts\python.exe", bat)
        self.assertNotIn("python -m pip install", bat)
        sh = (ROOT / "build_desktop.sh").read_text(encoding="utf-8")
        self.assertIn(".venv/bin/python", sh)
        spec = (ROOT / "story_canvas.spec").read_text(encoding="utf-8")
        self.assertIn('name="StoryCanvas"', spec)
        self.assertIn("StoryCanvas.exe", spec)
        self.assertIn('icon="app.ico"', spec)
        self.assertIn("Story Canvas.app", spec)
        self.assertIn('"tkinter"', spec)
        linux = (ROOT / "story-canvas.desktop").read_text(encoding="utf-8")
        self.assertIn("Icon=icons/app-icon.png", linux)

    def test_icons_are_real_image_files(self) -> None:
        ico = (ROOT / "app.ico").read_bytes()
        self.assertEqual(ico[:4], b"\x00\x00\x01\x00")
        self.assertGreaterEqual(int.from_bytes(ico[4:6], "little"), 4)
        png = ROOT / "icons" / "app-icon.png"
        self.assertTrue(png.is_file())
        self.assertEqual(png.read_bytes()[:8], b"\x89PNG\r\n\x1a\n")
        mark = ROOT / "icons" / "app-icon-32.png"
        self.assertTrue(mark.is_file())
        raw = mark.read_bytes()
        self.assertEqual(raw[:8], b"\x89PNG\r\n\x1a\n")
        self.assertLess(mark.stat().st_size, 8_000)
        self.assertTrue((ROOT / "app.icns").is_file())
        self.assertEqual((ROOT / "app.icns").read_bytes()[:4], b"icns")
        html = (ROOT / "index.html").read_text(encoding="utf-8")
        self.assertIn('rel="icon"', html)
        self.assertIn("icons/app-icon.png", html)

    def test_desktop_palette_and_helpers(self) -> None:
        import desktop
        import serve

        self.assertEqual(desktop.STATUS_PALETTE["copper"], "#c45c26")
        self.assertEqual(desktop.STATUS_PALETTE["stage"], "#0f1116")
        self.assertTrue(callable(desktop.build_status_chrome))
        self.assertTrue(callable(desktop.apply_window_icon))
        self.assertEqual(desktop.browse_url("0.0.0.0", 8765), "http://127.0.0.1:8765")
        self.assertEqual(desktop.browse_url("127.0.0.1", 9000), "http://127.0.0.1:9000")
        self.assertFalse(desktop.health_ok("http://127.0.0.1:1"))
        self.assertFalse(desktop.wait_until_healthy("http://127.0.0.1:1", timeout_s=0.2))
        self.assertTrue(desktop._is_app_browser("/usr/bin/google-chrome"))
        self.assertTrue(desktop._is_app_browser(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"))
        self.assertFalse(desktop._is_app_browser("/usr/bin/firefox"))
        args = desktop.app_browser_args("/usr/bin/msedge", "http://127.0.0.1:8765")
        self.assertEqual(args[0], "/usr/bin/msedge")
        self.assertIn("--app=http://127.0.0.1:8765", args)
        self.assertIn("--start-maximized", args)
        self.assertNotIn("--new-window", args)
        src = (ROOT / "desktop.py").read_text(encoding="utf-8")
        self.assertIn("460, 286", src)
        self.assertIn("Close this window to stop the app.", src)
        self.assertIn("Keep this window open while you present.", src)
        opened: list[str] = []
        desktop.open_browser("http://127.0.0.1:8765", opener=opened.append)
        self.assertEqual(opened, ["http://127.0.0.1:8765"])
        ico, png = desktop.window_icon_paths()
        self.assertTrue(ico.is_file())
        self.assertTrue(png.is_file())
        self.assertTrue(png.name.endswith("app-icon-32.png"))
        self.assertTrue(str(serve.user_data_dir()).endswith("StoryCanvas") or "story-canvas" in str(serve.user_data_dir()))

    def test_zip_share_writes_readme(self) -> None:
        from zip_share import exe_name, finish_share, platform_tag

        self.assertEqual(exe_name("Windows"), "StoryCanvas.exe")
        self.assertEqual(exe_name("Linux"), "StoryCanvas")
        self.assertEqual(platform_tag("Darwin"), "macos")
        with tempfile.TemporaryDirectory() as tmp:
            share = Path(tmp) / "StoryCanvas"
            share.mkdir()
            (share / "StoryCanvas").write_text("bin", encoding="utf-8")
            zipped = finish_share(share, dest_dir=Path(tmp))
            self.assertTrue(zipped.is_file())
            self.assertIn("StoryCanvas-", zipped.name)
            self.assertGreater(zipped.stat().st_size, 20)
            self.assertIn("Talks are stored", (share / "README.txt").read_text(encoding="utf-8"))

    def test_safe_main_writes_startup_log(self) -> None:
        import desktop

        root = Path(tempfile.mkdtemp(prefix="sc-desk-"))
        old_home = desktop.app_home
        old_main = desktop.main
        old_fatal = desktop.show_fatal
        old_server = desktop.start_server
        shown: list[str] = []
        try:
            desktop.app_home = lambda: root  # type: ignore[method-assign]
            desktop.main = lambda argv=None: (_ for _ in ()).throw(RuntimeError("no window"))  # type: ignore[method-assign]
            desktop.show_fatal = lambda message, title="Story Canvas": shown.append(message)  # type: ignore[method-assign]
            self.assertEqual(desktop._safe_main(), 1)
            log = (root / desktop.STARTUP_LOG_NAME).read_text(encoding="utf-8")
            self.assertIn("no window", log)
            self.assertTrue(shown and "no window" in shown[0])
            desktop.start_server = lambda host, port: (_ for _ in ()).throw(RuntimeError("server down"))  # type: ignore[method-assign]
            errors: list[str] = []
            desktop.start_server_logged("127.0.0.1", 1, errors)
            self.assertTrue(errors and "server down" in errors[0])
        finally:
            desktop.app_home = old_home
            desktop.main = old_main
            desktop.show_fatal = old_fatal
            desktop.start_server = old_server

    def test_desktop_main_starts_server(self) -> None:
        import desktop

        sock = __import__("socket").socket()
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
        sock.close()
        opened: list[str] = []
        keys = ("HOST", "PORT", "STORY_CANVAS_ONCE", "STORY_CANVAS_DATA")
        old = {key: os.environ.get(key) for key in keys}
        real_open = desktop.open_browser
        with tempfile.TemporaryDirectory() as tmp:
            try:
                os.environ["HOST"] = "127.0.0.1"
                os.environ["PORT"] = str(port)
                os.environ["STORY_CANVAS_ONCE"] = "1"
                os.environ["STORY_CANVAS_DATA"] = tmp
                desktop.open_browser = lambda url, opener=None: opened.append(url)  # type: ignore[method-assign]
                rc = desktop.main([])
                self.assertEqual(rc, 0)
                self.assertEqual(opened, [f"http://127.0.0.1:{port}"])
                self.assertTrue(desktop.health_ok(f"http://127.0.0.1:{port}"))
            finally:
                desktop.open_browser = real_open
                for key, value in old.items():
                    if value is None:
                        os.environ.pop(key, None)
                    else:
                        os.environ[key] = value


if __name__ == "__main__":
    unittest.main()
