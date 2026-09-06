#!/usr/bin/env python3
"""Story Canvas host: static UI + story/media API (no extra deps)."""

from __future__ import annotations

import argparse
import cgi
import json
import os
import re
import shutil
import threading
import uuid
import webbrowser
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any
from urllib.parse import unquote, urlparse

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"
STORIES = DATA / "stories"
MEDIA = DATA / "media"
DEFAULT_PORT = 8765
SAFE_ID = re.compile(r"^[A-Za-z0-9_-]{4,80}$")
SAFE_FILE = re.compile(r"^[A-Za-z0-9._-]{1,120}$")
MAX_UPLOAD = 8 * 1024 * 1024
EXT = {
    "image/jpeg": ".jpg",
    "image/jpg": ".jpg",
    "image/png": ".png",
    "image/webp": ".webp",
    "image/gif": ".gif",
    "image/svg+xml": ".svg",
}


def ensure_dirs() -> None:
    STORIES.mkdir(parents=True, exist_ok=True)
    MEDIA.mkdir(parents=True, exist_ok=True)


def story_path(story_id: str) -> Path:
    if not SAFE_ID.match(story_id):
        raise ValueError("bad story id")
    return STORIES / f"{story_id}.json"


def load_story(story_id: str) -> dict[str, Any]:
    path = story_path(story_id)
    if not path.is_file():
        raise FileNotFoundError(story_id)
    return json.loads(path.read_text(encoding="utf-8"))


def save_story(doc: dict[str, Any]) -> dict[str, Any]:
    story_id = str(doc.get("id") or "")
    if not SAFE_ID.match(story_id):
        raise ValueError("document needs a safe id")
    if doc.get("schema") not in (None, "story-canvas"):
        raise ValueError("unknown schema")
    doc.setdefault("schema", "story-canvas")
    doc.setdefault("version", 1)
    path = story_path(story_id)
    tmp = path.with_suffix(".json.tmp")
    tmp.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
    tmp.replace(path)
    (MEDIA / story_id).mkdir(parents=True, exist_ok=True)
    return doc


def list_stories() -> list[dict[str, Any]]:
    rows = []
    for path in sorted(STORIES.glob("*.json")):
        try:
            doc = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            continue
        rows.append(
            {
                "id": doc.get("id") or path.stem,
                "title": doc.get("title") or "Untitled",
                "updatedAt": doc.get("updatedAt") or "",
                "blockCount": len(doc.get("blocks") or []),
                "mode": doc.get("mode") or "edit",
            }
        )
    rows.sort(key=lambda row: row.get("updatedAt") or "", reverse=True)
    return rows


def delete_story(story_id: str) -> None:
    path = story_path(story_id)
    if path.is_file():
        path.unlink()
    media = MEDIA / story_id
    if media.is_dir():
        shutil.rmtree(media)


def write_upload(story_id: str, filename: str, content_type: str, body: bytes) -> str:
    if not SAFE_ID.match(story_id):
        raise ValueError("bad story id")
    if len(body) > MAX_UPLOAD:
        raise ValueError("image too large (8MB)")
    ext = EXT.get((content_type or "").split(";")[0].strip().lower())
    if not ext:
        suffix = Path(filename or "").suffix.lower()
        ext = suffix if suffix in {".jpg", ".jpeg", ".png", ".webp", ".gif", ".svg"} else ""
    if not ext:
        raise ValueError("unsupported image type")
    if ext == ".jpeg":
        ext = ".jpg"
    name = f"{uuid.uuid4().hex}{ext}"
    dest_dir = MEDIA / story_id
    dest_dir.mkdir(parents=True, exist_ok=True)
    (dest_dir / name).write_bytes(body)
    return f"/media/{story_id}/{name}"


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args: Any, **kwargs: Any) -> None:
        super().__init__(*args, directory=str(ROOT), **kwargs)

    def log_message(self, fmt: str, *args: Any) -> None:
        print(f"{self.address_string()} {fmt % args}")

    def end_headers(self) -> None:
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def json(self, payload: Any, status: int = 200) -> None:
        data = json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def error_json(self, message: str, status: int = 400) -> None:
        self.json({"ok": False, "error": message}, status)

    def read_json(self) -> dict[str, Any]:
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length) if length else b"{}"
        data = json.loads(raw.decode("utf-8") or "{}")
        if not isinstance(data, dict):
            raise ValueError("JSON object required")
        return data

    def do_HEAD(self) -> None:  # noqa: N802
        parsed = urlparse(self.path)
        if parsed.path.startswith("/api/") or parsed.path.startswith("/media/"):
            self.send_response(200)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.end_headers()
            return
        return SimpleHTTPRequestHandler.do_HEAD(self)

    def do_GET(self) -> None:  # noqa: N802
        parsed = urlparse(self.path)
        path = unquote(parsed.path)
        if path == "/api/health":
            self.json(
                {
                    "ok": True,
                    "app": "story-canvas",
                    "stories": len(list_stories()),
                    "data": str(DATA),
                }
            )
            return
        if path == "/api/stories":
            self.json({"ok": True, "stories": list_stories()})
            return
        if path.startswith("/api/stories/"):
            story_id = path.split("/")[3]
            try:
                self.json({"ok": True, "story": load_story(story_id)})
            except FileNotFoundError:
                self.error_json("story not found", 404)
            except ValueError as exc:
                self.error_json(str(exc), 400)
            return
        if path.startswith("/media/"):
            parts = path.split("/")
            if len(parts) == 4 and SAFE_ID.match(parts[2]) and SAFE_FILE.match(parts[3]):
                file_path = (MEDIA / parts[2] / parts[3]).resolve()
                if str(file_path).startswith(str(MEDIA.resolve())) and file_path.is_file():
                    self.path = f"/data/media/{parts[2]}/{parts[3]}"
                    return SimpleHTTPRequestHandler.do_GET(self)
            self.error_json("media not found", 404)
            return
        return SimpleHTTPRequestHandler.do_GET(self)

    def do_POST(self) -> None:  # noqa: N802
        parsed = urlparse(self.path)
        path = unquote(parsed.path)
        if path == "/api/stories":
            try:
                body = self.read_json()
                doc = body.get("story") if "story" in body else body
                if not doc.get("id"):
                    doc["id"] = f"doc_{uuid.uuid4().hex[:12]}"
                saved = save_story(doc)
                self.json({"ok": True, "story": saved}, 201)
            except (ValueError, json.JSONDecodeError) as exc:
                self.error_json(str(exc), 400)
            return
        if path.startswith("/api/stories/") and path.endswith("/media"):
            story_id = path.split("/")[3]
            try:
                story_path(story_id)
            except ValueError as exc:
                self.error_json(str(exc), 400)
                return
            ctype = self.headers.get("Content-Type", "")
            if "multipart/form-data" in ctype:
                form = cgi.FieldStorage(
                    fp=self.rfile,
                    headers=self.headers,
                    environ={
                        "REQUEST_METHOD": "POST",
                        "CONTENT_TYPE": ctype,
                        "CONTENT_LENGTH": self.headers.get("Content-Length", "0"),
                    },
                )
                upload = form["file"] if "file" in form else None
                if upload is None or not getattr(upload, "file", None):
                    self.error_json("missing file field")
                    return
                body = upload.file.read(MAX_UPLOAD + 1)
                filename = getattr(upload, "filename", "") or "frame"
                content_type = getattr(upload, "type", "") or "application/octet-stream"
            else:
                length = int(self.headers.get("Content-Length") or 0)
                body = self.rfile.read(length)
                filename = self.headers.get("X-Filename", "frame")
                content_type = ctype or "application/octet-stream"
            try:
                src = write_upload(story_id, filename, content_type, body)
                self.json({"ok": True, "src": src})
            except ValueError as exc:
                self.error_json(str(exc), 400)
            return
        self.error_json("not found", 404)

    def do_PUT(self) -> None:  # noqa: N802
        parsed = urlparse(self.path)
        path = unquote(parsed.path)
        if not path.startswith("/api/stories/"):
            self.error_json("not found", 404)
            return
        story_id = path.split("/")[3]
        try:
            doc = self.read_json()
            incoming = doc.get("story") if "story" in doc else doc
            incoming["id"] = story_id
            saved = save_story(incoming)
            self.json({"ok": True, "story": saved})
        except (ValueError, json.JSONDecodeError) as exc:
            self.error_json(str(exc), 400)

    def do_DELETE(self) -> None:  # noqa: N802
        parsed = urlparse(self.path)
        path = unquote(parsed.path)
        if not path.startswith("/api/stories/"):
            self.error_json("not found", 404)
            return
        story_id = path.split("/")[3]
        try:
            delete_story(story_id)
            self.json({"ok": True})
        except ValueError as exc:
            self.error_json(str(exc), 400)


def listen_hosts(extra: str | None) -> list[str]:
    hosts = ["127.0.0.1"]
    if extra:
        hosts.append(extra)
    try:
        import subprocess

        ip = subprocess.check_output(["tailscale", "ip", "-4"], text=True).strip()
        if ip and ip not in hosts:
            hosts.append(ip)
    except (OSError, subprocess.CalledProcessError):
        pass
    return hosts


def main() -> None:
    parser = argparse.ArgumentParser(description="Story Canvas host")
    parser.add_argument("--port", type=int, default=int(os.environ.get("PORT", DEFAULT_PORT)))
    parser.add_argument("--bind", default=os.environ.get("STORY_CANVAS_BIND", ""))
    parser.add_argument("--no-browser", action="store_true")
    args = parser.parse_args()
    ensure_dirs()
    hosts = listen_hosts(args.bind or None)
    threads = []
    for host in hosts:
        httpd = ThreadingHTTPServer((host, args.port), Handler)
        httpd.allow_reuse_address = True
        thread = threading.Thread(target=httpd.serve_forever, daemon=True)
        thread.start()
        threads.append(thread)
        print(f"Story Canvas  http://{host}:{args.port}/")
    if not args.no_browser:
        webbrowser.open(f"http://127.0.0.1:{args.port}/")
    try:
        threads[0].join()
    except KeyboardInterrupt:
        print("\nstopped")


if __name__ == "__main__":
    main()
