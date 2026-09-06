#!/usr/bin/env python3
"""The downloadable AI skill stays aligned with schema v1."""

from __future__ import annotations

import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SKILL = ROOT / "skill" / "story-canvas-author" / "SKILL.md"
EXAMPLE = ROOT / "skill" / "story-canvas-author" / "example.story.json"
HTML = (ROOT / "index.html").read_text(encoding="utf-8")


class SkillContractTests(unittest.TestCase):
    def test_skill_file_exists(self) -> None:
        text = SKILL.read_text(encoding="utf-8")
        self.assertIn("name: story-canvas-author", text)
        self.assertIn("schema", text)
        self.assertIn("story-canvas", text)
        self.assertIn("checklist", text)
        self.assertIn("coverable", text)
        self.assertIn(".story.json", text)
        self.assertIn("## Recipes", text)
        self.assertIn("## Cards", text)
        self.assertIn('"layout": "compare"', text)
        self.assertIn('"layout": "steps"', text)
        self.assertIn('"tone": "ink"', text)
        self.assertIn('"href":', text)

    def test_example_is_v1(self) -> None:
        doc = json.loads(EXAMPLE.read_text(encoding="utf-8"))
        self.assertEqual(doc["schema"], "story-canvas")
        self.assertEqual(doc["version"], 1)
        self.assertEqual(doc["title"], doc["blocks"][0]["text"])
        self.assertEqual(doc["blocks"][0]["type"], "title")
        self.assertEqual(doc["blocks"][1]["type"], "subtitle")
        types = [b["type"] for b in doc["blocks"]]
        self.assertIn("checklist", types)
        self.assertIn("metric", types)
        for block in doc["blocks"]:
            if block["type"] == "metric":
                self.assertFalse(block.get("coverable"))
            self.assertTrue(block["id"].startswith("blk_"))
        checks = next(b for b in doc["blocks"] if b["type"] == "checklist")
        self.assertGreaterEqual(len(checks["items"]), 2)
        self.assertEqual(doc["coverage"]["checked"], [])
        self.assertTrue(doc["sequences"])
        kinds = [frame["kind"] for seq in doc["sequences"] for frame in seq["frames"]]
        self.assertIn("card", kinds)
        layouts = {frame.get("layout") for seq in doc["sequences"] for frame in seq["frames"]}
        self.assertTrue({"compare", "steps", "quote"} <= layouts)

    def test_ui_points_at_skill_files(self) -> None:
        self.assertIn('href="skill/story-canvas-author/SKILL.md"', HTML)
        self.assertIn('href="skill/story-canvas-author/example.story.json"', HTML)
        self.assertIn('download="story-canvas-author.SKILL.md"', HTML)


if __name__ == "__main__":
    unittest.main()
