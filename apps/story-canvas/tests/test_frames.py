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
        self.assertIn("## Cards", SKILL)
        self.assertIn("href", SKILL)
        for layout in ("stage", "split", "quote", "diagram", "compare", "steps"):
            self.assertIn(layout, SKILL)
        for tone in ("neutral", "warn", "ok", "ink", "copper"):
            self.assertIn(tone, SKILL)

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
const steps = M.normalizeFrame({
  kind: "card",
  layout: "steps",
  tone: "ink",
  items: [{ mark: "to", text: "POST" }, { mark: "wait", text: "429" }],
}, 2);
const html = M.renderCardHtml({
  layout: "compare",
  tone: "warn",
  title: "The fork",
  left: { title: "Naive", body: "New key", mark: "break" },
  right: { title: "Correct", body: "Same key", mark: "ok" },
});
const quote = M.renderCardHtml({ layout: "quote", body: "Hold the key.", title: "QA" });
const parsed = M.parseCardItemLines("to Checkout\nwait 429\nbare line");
const linked = M.normalizeFrame({ src: "/media/doc_x/a.png", href: "https://example.com/docs" }, 3);
const badHref = M.sanitizeHref("javascript:alert(1)");
const goodHref = M.sanitizeHref("https://example.com/path");
console.log(JSON.stringify({
  imageKind: image.kind,
  cardKind: card.kind,
  cardMark: card.mark,
  cardLayout: card.layout,
  cardTone: card.tone,
  dirty: dirty,
  cleanHasPath: clean.includes("path"),
  migratedKinds: migrated.sequences[0].frames.map((f) => f.kind),
  migratedDefaults: migrated.sequences[0].frames[1],
  stepsLayout: steps.layout,
  stepsTone: steps.tone,
  stepsCount: steps.items.length,
  hasContent: M.cardHasContent({ footer: "Remember" }),
  htmlHasCols: html.includes("card-cols") && html.includes("Naive"),
  quoteHasCite: quote.includes("card-quote") && quote.includes("QA"),
  parsedMarks: parsed.map((item) => item.mark),
  parsedTexts: parsed.map((item) => item.text),
  href: linked.href,
  badHref: badHref,
  goodHref: goodHref,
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
        self.assertEqual(data["cardLayout"], "stage")
        self.assertEqual(data["cardTone"], "neutral")
        self.assertEqual(data["dirty"], "")
        self.assertTrue(data["cleanHasPath"])
        self.assertEqual(data["migratedKinds"], ["image", "card"])
        self.assertEqual(data["migratedDefaults"]["layout"], "stage")
        self.assertEqual(data["migratedDefaults"]["tone"], "neutral")
        self.assertEqual(data["stepsLayout"], "steps")
        self.assertEqual(data["stepsTone"], "ink")
        self.assertEqual(data["stepsCount"], 2)
        self.assertTrue(data["hasContent"])
        self.assertTrue(data["htmlHasCols"])
        self.assertTrue(data["quoteHasCite"])
        self.assertEqual(data["parsedMarks"], ["to", "wait", ""])
        self.assertEqual(data["parsedTexts"], ["Checkout", "429", "bare line"])
        self.assertEqual(data["href"], "https://example.com/docs")
        self.assertEqual(data["badHref"], "")
        self.assertEqual(data["goodHref"], "https://example.com/path")


if __name__ == "__main__":
    unittest.main()
