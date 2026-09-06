#!/usr/bin/env python3
"""Story Canvas host: static UI + story/media API (no extra deps)."""

from __future__ import annotations

import argparse
import cgi
import json
import os
import re
import shutil
import sys
import threading
import uuid
import webbrowser
from datetime import datetime, timezone
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any
from urllib.parse import unquote, urlparse

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"
STORIES = DATA / "stories"
MEDIA = DATA / "media"
QUIET = False
DEFAULT_PORT = 8765
SAFE_ID = re.compile(r"^[A-Za-z0-9_-]{4,80}$")
SAFE_FILE = re.compile(r"^[A-Za-z0-9._-]{1,120}$")
MAX_UPLOAD = 8 * 1024 * 1024
WRITE_LOCK = threading.Lock()
FEATURES = [
    "host-store",
    "revision",
    "copy",
    "import",
    "media-list",
    "media-delete",
]
EXT = {
    "image/jpeg": ".jpg",
    "image/jpg": ".jpg",
    "image/png": ".png",
    "image/webp": ".webp",
    "image/gif": ".gif",
    "image/svg+xml": ".svg",
}


class StoryConflict(Exception):
    def __init__(self, story: dict[str, Any]) -> None:
        super().__init__("story changed on another device")
        self.story = story


def asset_root() -> Path:
    meipass = getattr(sys, "_MEIPASS", None)
    if getattr(sys, "frozen", False) and meipass:
        return Path(meipass)
    return Path(__file__).resolve().parent


def user_data_dir() -> Path:
    if sys.platform == "win32":
        base = os.environ.get("APPDATA") or str(Path.home() / "AppData" / "Roaming")
        return Path(base) / "StoryCanvas"
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Application Support" / "StoryCanvas"
    xdg = os.environ.get("XDG_DATA_HOME")
    if xdg:
        return Path(xdg) / "story-canvas"
    return Path.home() / ".local" / "share" / "story-canvas"


def default_data_root() -> Path:
    env = (os.environ.get("STORY_CANVAS_DATA") or "").strip()
    if env:
        return Path(env)
    if getattr(sys, "frozen", False):
        return user_data_dir()
    return asset_root() / "data"


def configure_assets(root: Path) -> None:
    global ROOT
    ROOT = Path(root)


def configure_data(root: Path) -> None:
    global DATA, STORIES, MEDIA
    DATA = Path(root)
    STORIES = DATA / "stories"
    MEDIA = DATA / "media"
    ensure_dirs()


def ensure_dirs() -> None:
    STORIES.mkdir(parents=True, exist_ok=True)
    MEDIA.mkdir(parents=True, exist_ok=True)


def now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%f")[:-3] + "Z"


def story_path(story_id: str) -> Path:
    if not SAFE_ID.match(story_id):
        raise ValueError("bad story id")
    return STORIES / f"{story_id}.json"


def load_story(story_id: str) -> dict[str, Any]:
    path = story_path(story_id)
    if not path.is_file():
        raise FileNotFoundError(story_id)
    return json.loads(path.read_text(encoding="utf-8"))


def rewrite_media(doc: dict[str, Any], old_id: str, new_id: str) -> dict[str, Any]:
    if not old_id or old_id == new_id:
        return doc
    return json.loads(json.dumps(doc).replace(f"/media/{old_id}/", f"/media/{new_id}/"))


def coverage_row(doc: dict[str, Any]) -> dict[str, int]:
    checked = set(((doc.get("coverage") or {}).get("checked")) or [])
    points = 0
    covered = 0
    for block in doc.get("blocks") or []:
        if not isinstance(block, dict):
            continue
        if block.get("type") == "checklist":
            for item in block.get("items") or []:
                if not isinstance(item, dict):
                    continue
                points += 1
                if f"{block.get('id')}:{item.get('id')}" in checked:
                    covered += 1
        elif block.get("coverable"):
            points += 1
            if block.get("id") in checked:
                covered += 1
    pct = round(100 * covered / points) if points else 0
    return {"covered": covered, "total": points, "pct": pct}


def media_count(story_id: str) -> int:
    dest = MEDIA / story_id
    if not dest.is_dir():
        return 0
    return sum(1 for path in dest.iterdir() if path.is_file())


def list_media(story_id: str) -> list[dict[str, Any]]:
    if not SAFE_ID.match(story_id):
        raise ValueError("bad story id")
    dest = MEDIA / story_id
    if not dest.is_dir():
        return []
    rows = []
    for path in sorted(dest.iterdir()):
        if path.is_file() and SAFE_FILE.match(path.name):
            rows.append(
                {
                    "name": path.name,
                    "src": f"/media/{story_id}/{path.name}",
                    "bytes": path.stat().st_size,
                }
            )
    return rows


def delete_media(story_id: str, name: str) -> None:
    if not SAFE_ID.match(story_id):
        raise ValueError("bad story id")
    if not SAFE_FILE.match(name):
        raise ValueError("bad file")
    dest_dir = (MEDIA / story_id).resolve()
    path = (dest_dir / name).resolve()
    if path.parent != dest_dir:
        raise ValueError("bad file")
    if path.is_file():
        path.unlink()


def save_story(doc: dict[str, Any], *, expect_revision: bool = False) -> dict[str, Any]:
    story_id = str(doc.get("id") or "")
    if not SAFE_ID.match(story_id):
        raise ValueError("document needs a safe id")
    if doc.get("schema") not in (None, "story-canvas"):
        raise ValueError("unknown schema")
    doc.setdefault("schema", "story-canvas")
    doc.setdefault("version", 1)
    if int(doc.get("version") or 1) > 1:
        raise ValueError("this host speaks story-canvas v1")
    path = story_path(story_id)
    with WRITE_LOCK:
        current_rev = 0
        if path.is_file():
            current = json.loads(path.read_text(encoding="utf-8"))
            current_rev = int(current.get("revision") or 0)
            incoming_rev = int(doc.get("revision") or 0)
            if expect_revision and incoming_rev != current_rev:
                raise StoryConflict(current)
        doc["revision"] = current_rev + 1
        doc.setdefault("updatedAt", now_iso())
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
        story_id = str(doc.get("id") or path.stem)
        cover = coverage_row(doc)
        rows.append(
            {
                "id": story_id,
                "title": doc.get("title") or "Untitled",
                "updatedAt": doc.get("updatedAt") or "",
                "blockCount": len(doc.get("blocks") or []),
                "sequenceCount": len(doc.get("sequences") or []),
                "revision": int(doc.get("revision") or 0),
                "mode": doc.get("mode") or "edit",
                "theme": doc.get("theme") or "stage",
                "coverage": cover,
                "mediaCount": media_count(story_id),
            }
        )
    rows.sort(key=lambda row: row.get("updatedAt") or "", reverse=True)
    return rows


def delete_story(story_id: str) -> None:
    path = story_path(story_id)
    with WRITE_LOCK:
        if path.is_file():
            path.unlink()
        media = MEDIA / story_id
        if media.is_dir():
            shutil.rmtree(media)


def base_title(title: str) -> str:
    text = str(title or "Untitled").strip()
    while text.lower().startswith("copy of "):
        text = text[8:].strip()
    text = re.sub(r"\s+\(\d+\)$", "", text).strip()
    return text or "Untitled"


def next_copy_title(title: str, existing: list[str] | None = None) -> str:
    base = base_title(title)
    taken = set(existing or [])
    n = 2
    candidate = f"{base} ({n})"
    while candidate in taken:
        n += 1
        candidate = f"{base} ({n})"
    return candidate


def copy_story(story_id: str, title: str | None = None) -> dict[str, Any]:
    doc = load_story(story_id)
    new_id = f"doc_{uuid.uuid4().hex[:12]}"
    copied = rewrite_media(doc, story_id, new_id)
    copied["id"] = new_id
    copied["title"] = title or next_copy_title(
        str(doc.get("title") or "Untitled"),
        [str(row.get("title") or "") for row in list_stories()],
    )
    copied["createdAt"] = now_iso()
    copied["updatedAt"] = copied["createdAt"]
    copied["revision"] = 0
    copied["mode"] = "edit"
    saved = save_story(copied, expect_revision=False)
    src = MEDIA / story_id
    dest = MEDIA / new_id
    if src.is_dir():
        shutil.copytree(src, dest, dirs_exist_ok=True)
    return saved


def import_story(doc: dict[str, Any], *, replace: bool = False) -> dict[str, Any]:
    old_id = str(doc.get("id") or "")
    exists = bool(old_id and SAFE_ID.match(old_id) and story_path(old_id).is_file())
    if not SAFE_ID.match(old_id) or (exists and not replace):
        new_id = f"doc_{uuid.uuid4().hex[:12]}"
        if SAFE_ID.match(old_id):
            doc = rewrite_media(doc, old_id, new_id)
        doc["id"] = new_id
        doc["revision"] = 0
    doc.setdefault("createdAt", now_iso())
    doc["updatedAt"] = now_iso()
    return save_story(doc, expect_revision=replace and exists)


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


def path_parts(path: str) -> list[str]:
    return [part for part in unquote(path).split("/") if part]


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args: Any, **kwargs: Any) -> None:
        super().__init__(*args, directory=str(ROOT), **kwargs)

    def log_message(self, fmt: str, *args: Any) -> None:
        if QUIET:
            return
        print(f"{self.address_string()} {fmt % args}")

    def send_local_file(self, path: Path) -> None:
        data = path.read_bytes()
        self.send_response(200)
        self.send_header("Content-Type", self.guess_type(str(path)))
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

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

    def error_json(self, message: str, status: int = 400, extra: dict[str, Any] | None = None) -> None:
        payload = {"ok": False, "error": message}
        if extra:
            payload.update(extra)
        self.json(payload, status)

    def read_json(self) -> dict[str, Any]:
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length) if length else b"{}"
        data = json.loads(raw.decode("utf-8") or "{}")
        if not isinstance(data, dict):
            raise ValueError("JSON object required")
        return data

    def unwrap_story(self, body: dict[str, Any]) -> dict[str, Any]:
        doc = body.get("story") if isinstance(body.get("story"), dict) else body
        if not isinstance(doc, dict):
            raise ValueError("JSON object required")
        return doc

    def read_upload(self) -> tuple[str, str, bytes]:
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
                raise ValueError("missing file field")
            body = upload.file.read(MAX_UPLOAD + 1)
            filename = getattr(upload, "filename", "") or "frame"
            content_type = getattr(upload, "type", "") or "application/octet-stream"
            return filename, content_type, body
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length)
        filename = self.headers.get("X-Filename", "frame")
        return filename, ctype or "application/octet-stream", body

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
        parts = path_parts(parsed.path)
        if parts == ["api", "health"]:
            self.json(
                {
                    "ok": True,
                    "app": "story-canvas",
                    "stories": len(list_stories()),
                    "data": str(DATA),
                    "features": FEATURES,
                }
            )
            return
        if parts == ["api", "stories"]:
            self.json({"ok": True, "stories": list_stories()})
            return
        if len(parts) == 4 and parts[:2] == ["api", "stories"] and parts[3] == "media":
            try:
                self.json({"ok": True, "media": list_media(parts[2])})
            except ValueError as exc:
                self.error_json(str(exc), 400)
            return
        if len(parts) == 3 and parts[:2] == ["api", "stories"]:
            try:
                self.json({"ok": True, "story": load_story(parts[2])})
            except FileNotFoundError:
                self.error_json("story not found", 404)
            except ValueError as exc:
                self.error_json(str(exc), 400)
            return
        if len(parts) == 3 and parts[0] == "media":
            if SAFE_ID.match(parts[1]) and SAFE_FILE.match(parts[2]):
                file_path = (MEDIA / parts[1] / parts[2]).resolve()
                if str(file_path).startswith(str(MEDIA.resolve())) and file_path.is_file():
                    return self.send_local_file(file_path)
            self.error_json("media not found", 404)
            return
        return SimpleHTTPRequestHandler.do_GET(self)

    def do_POST(self) -> None:  # noqa: N802
        parsed = urlparse(self.path)
        parts = path_parts(parsed.path)
        if parts == ["api", "stories", "import"]:
            try:
                body = self.read_json()
                saved = import_story(self.unwrap_story(body), replace=bool(body.get("replace")))
                self.json({"ok": True, "story": saved}, 201)
            except (ValueError, json.JSONDecodeError) as exc:
                self.error_json(str(exc), 400)
            except StoryConflict as exc:
                self.error_json(str(exc), 409, {"story": exc.story})
            return
        if parts == ["api", "stories"]:
            try:
                body = self.read_json()
                doc = self.unwrap_story(body)
                if not doc.get("id"):
                    doc["id"] = f"doc_{uuid.uuid4().hex[:12]}"
                saved = save_story(doc, expect_revision=False)
                self.json({"ok": True, "story": saved}, 201)
            except (ValueError, json.JSONDecodeError) as exc:
                self.error_json(str(exc), 400)
            return
        if len(parts) == 4 and parts[:2] == ["api", "stories"] and parts[3] == "copy":
            try:
                body = {}
                if int(self.headers.get("Content-Length") or 0):
                    body = self.read_json()
                saved = copy_story(parts[2], body.get("title") if isinstance(body, dict) else None)
                self.json({"ok": True, "story": saved}, 201)
            except FileNotFoundError:
                self.error_json("story not found", 404)
            except (ValueError, json.JSONDecodeError) as exc:
                self.error_json(str(exc), 400)
            return
        if len(parts) == 4 and parts[:2] == ["api", "stories"] and parts[3] == "media":
            try:
                story_path(parts[2])
                filename, content_type, body = self.read_upload()
                src = write_upload(parts[2], filename, content_type, body)
                self.json({"ok": True, "src": src})
            except ValueError as exc:
                self.error_json(str(exc), 400)
            return
        self.error_json("not found", 404)

    def do_PUT(self) -> None:  # noqa: N802
        parts = path_parts(urlparse(self.path).path)
        if len(parts) != 3 or parts[:2] != ["api", "stories"]:
            self.error_json("not found", 404)
            return
        try:
            body = self.read_json()
            incoming = self.unwrap_story(body)
            incoming["id"] = parts[2]
            saved = save_story(incoming, expect_revision=True)
            self.json({"ok": True, "story": saved})
        except StoryConflict as exc:
            self.error_json(str(exc), 409, {"story": exc.story})
        except FileNotFoundError:
            self.error_json("story not found", 404)
        except (ValueError, json.JSONDecodeError) as exc:
            self.error_json(str(exc), 400)

    def do_DELETE(self) -> None:  # noqa: N802
        parts = path_parts(urlparse(self.path).path)
        if len(parts) == 5 and parts[:2] == ["api", "stories"] and parts[3] == "media":
            try:
                delete_media(parts[2], parts[4])
                self.json({"ok": True})
            except ValueError as exc:
                self.error_json(str(exc), 400)
            return
        if len(parts) == 3 and parts[:2] == ["api", "stories"]:
            try:
                delete_story(parts[2])
                self.json({"ok": True})
            except ValueError as exc:
                self.error_json(str(exc), 400)
            return
        self.error_json("not found", 404)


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
    parser.add_argument("--data-dir", default=os.environ.get("STORY_CANVAS_DATA", ""))
    parser.add_argument("--no-browser", action="store_true")
    args = parser.parse_args()
    configure_assets(asset_root())
    configure_data(Path(args.data_dir) if args.data_dir else default_data_root())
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
