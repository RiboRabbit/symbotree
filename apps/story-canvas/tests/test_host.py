#!/usr/bin/env python3
"""Host API tests for Story Canvas. Run: python3 tests/test_host.py"""

from __future__ import annotations

import json
import sys
import tempfile
import threading
import unittest
import urllib.error
import urllib.request
from http.server import ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import serve  # noqa: E402


def story(title: str = "Retry", story_id: str = "doc_testhost01") -> dict:
    return {
        "schema": "story-canvas",
        "version": 1,
        "id": story_id,
        "title": title,
        "revision": 0,
        "mode": "edit",
        "theme": "stage",
        "blocks": [
            {
                "id": "blk_title",
                "type": "title",
                "text": title,
                "notes": "Open with the failure.",
                "marks": [],
            },
            {
                "id": "blk_check",
                "type": "checklist",
                "items": [{"id": "it_one", "text": "See the 429"}],
                "marks": [],
                "coverable": True,
            },
        ],
        "sequences": [],
        "coverage": {"checked": ["blk_check:it_one"]},
        "focusId": "blk_title",
    }


class HostTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tmp = tempfile.TemporaryDirectory()
        serve.configure_data(Path(cls.tmp.name))
        cls.httpd = ThreadingHTTPServer(("127.0.0.1", 0), serve.Handler)
        cls.port = cls.httpd.server_address[1]
        cls.thread = threading.Thread(target=cls.httpd.serve_forever, daemon=True)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls) -> None:
        cls.httpd.shutdown()
        cls.tmp.cleanup()

    def url(self, path: str) -> str:
        return f"http://127.0.0.1:{self.port}{path}"

    def req(self, path: str, method: str = "GET", payload: dict | None = None, raw: bytes | None = None, ctype: str | None = None) -> tuple[int, dict]:
        data = raw
        headers = {}
        if payload is not None:
            data = json.dumps(payload).encode("utf-8")
            headers["Content-Type"] = "application/json"
        if ctype:
            headers["Content-Type"] = ctype
        request = urllib.request.Request(self.url(path), data=data, method=method, headers=headers)
        try:
            with urllib.request.urlopen(request) as response:
                body = json.loads(response.read().decode("utf-8"))
                return response.status, body
        except urllib.error.HTTPError as exc:
            body = json.loads(exc.read().decode("utf-8") or "{}")
            return exc.code, body

    def test_copy_titles_do_not_nest(self) -> None:
        self.assertEqual(serve.next_copy_title("Retry on 429", ["Retry on 429"]), "Retry on 429 (2)")
        self.assertEqual(
            serve.next_copy_title("Copy of Copy of Retry on 429", ["Retry on 429", "Retry on 429 (2)"]),
            "Retry on 429 (3)",
        )

    def test_health_lists_features(self) -> None:
        status, body = self.req("/api/health")
        self.assertEqual(status, 200)
        self.assertTrue(body["ok"])
        self.assertIn("copy", body["features"])
        self.assertIn("revision", body["features"])

    def test_create_put_conflict_copy_import(self) -> None:
        created_status, created = self.req("/api/stories", "POST", {"story": story()})
        self.assertEqual(created_status, 201)
        doc = created["story"]
        self.assertEqual(doc["revision"], 1)
        self.assertEqual(doc["title"], "Retry")

        doc["title"] = "Retry on 429"
        put_status, put = self.req(f"/api/stories/{doc['id']}", "PUT", {"story": doc})
        self.assertEqual(put_status, 200)
        self.assertEqual(put["story"]["revision"], 2)

        stale = dict(doc)
        stale["title"] = "stale write"
        conflict_status, conflict = self.req(f"/api/stories/{doc['id']}", "PUT", {"story": stale})
        self.assertEqual(conflict_status, 409)
        self.assertEqual(conflict["story"]["title"], "Retry on 429")
        self.assertEqual(conflict["story"]["revision"], 2)

        list_status, listing = self.req("/api/stories")
        self.assertEqual(list_status, 200)
        row = listing["stories"][0]
        self.assertEqual(row["coverage"]["covered"], 1)
        self.assertEqual(row["blockCount"], 2)

        copy_status, copied = self.req(f"/api/stories/{doc['id']}/copy", "POST", {})
        self.assertEqual(copy_status, 201)
        self.assertNotEqual(copied["story"]["id"], doc["id"])
        self.assertEqual(copied["story"]["title"], "Retry on 429 (2)")

        imported_status, imported = self.req("/api/stories/import", "POST", {"story": story("Imported", "doc_testhost01")})
        self.assertEqual(imported_status, 201)
        self.assertNotEqual(imported["story"]["id"], "doc_testhost01")
        self.assertEqual(imported["story"]["title"], "Imported")

    def test_media_upload_list_delete(self) -> None:
        status, created = self.req("/api/stories", "POST", {"story": story("Media", "doc_testmedia1")})
        self.assertEqual(status, 201)
        png = (
            b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01"
            b"\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9cc``\x00\x00"
            b"\x00\x04\x00\x01\xf6\x178U\x00\x00\x00\x00IEND\xaeB`\x82"
        )
        up_status, uploaded = self.req(
            "/api/stories/doc_testmedia1/media",
            "POST",
            raw=png,
            ctype="image/png",
        )
        self.assertEqual(up_status, 200)
        self.assertTrue(uploaded["src"].startswith("/media/doc_testmedia1/"))
        name = uploaded["src"].rsplit("/", 1)[1]
        listed_status, listed = self.req("/api/stories/doc_testmedia1/media")
        self.assertEqual(listed_status, 200)
        self.assertEqual(len(listed["media"]), 1)
        del_status, _ = self.req(f"/api/stories/doc_testmedia1/media/{name}", "DELETE")
        self.assertEqual(del_status, 200)
        listed_status, listed = self.req("/api/stories/doc_testmedia1/media")
        self.assertEqual(listed_status, 200)
        self.assertEqual(listed["media"], [])

    def test_skill_is_served(self) -> None:
        request = urllib.request.Request(self.url("/skill/story-canvas-author/SKILL.md"))
        with urllib.request.urlopen(request) as response:
            body = response.read().decode("utf-8")
            self.assertEqual(response.status, 200)
            self.assertIn("name: story-canvas-author", body)
            self.assertIn("story-canvas", body)
        example = urllib.request.Request(self.url("/skill/story-canvas-author/example.story.json"))
        with urllib.request.urlopen(example) as response:
            doc = json.loads(response.read().decode("utf-8"))
            self.assertEqual(response.status, 200)
            self.assertEqual(doc["schema"], "story-canvas")
            self.assertEqual(doc["version"], 1)


if __name__ == "__main__":
    unittest.main()

