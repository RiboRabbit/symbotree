#!/usr/bin/env python3
"""Sequence cards migrate and SVG is stripped of scripts."""

from __future__ import annotations

import json
import os
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODEL = ROOT / "js" / "model.js"
SKILL = (ROOT / "skill" / "story-canvas-author" / "SKILL.md").read_text(encoding="utf-8")


class FrameCardTests(unittest.TestCase):
    def test_skill_documents_cards(self) -> None:
        self.assertIn('"kind": "card"', SKILL)
        self.assertIn("loop", SKILL)

    def test_normalize_and_sanitize(self) -> None:
        script = r"""
const fs = require("fs");
const vm = require("vm");
const sandbox = { window: {} };
vm.createContext(sandbox);
vm.runInContext(fs.readFileSync(process.env.MODEL_JS, "utf8"), sandbox);
const M = sandbox.window.StoryModel;
const image = M.normalizeFrame({ src: "/media/doc_x/a.png", caption: "one" }, 0);
const card = M.normalizeFrame({ title: "Same key", body: "Retry.", mark: "loop" }, 1);
const dirty = M.sanitizeSvg('<svg onload="alert(1)"><script>x</script></svg>');
const clean = M.sanitizeSvg('<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0 L10 10"/></svg>');
const migrated = M.migrate({
  schema: "story-canvas",
  version: 1,
  sequences: [{ id: "seq_a", frames: [{ src: "/media/doc_x/a.png" }, { title: "Link", mark: "to" }] }],
});
console.log(JSON.stringify({
  imageKind: image.kind,
  cardKind: card.kind,
  cardMark: card.mark,
  dirty: dirty,
  cleanHasPath: clean.includes("path"),
  migratedKinds: migrated.sequences[0].frames.map((f) => f.kind),
}));
"""
        env = os.environ.copy()
        env["MODEL_JS"] = str(MODEL)
        proc = subprocess.run(
            ["node", "-e", script],
            check=True,
            capture_output=True,
            text=True,
            env=env,
        )
        data = json.loads(proc.stdout)
        self.assertEqual(data["imageKind"], "image")
        self.assertEqual(data["cardKind"], "card")
        self.assertEqual(data["cardMark"], "loop")
        self.assertEqual(data["dirty"], "")
        self.assertTrue(data["cleanHasPath"])
        self.assertEqual(data["migratedKinds"], ["image", "card"])


if __name__ == "__main__":
    unittest.main()
