#!/usr/bin/env python3
"""UI contract tests: landmarks, ids, and design tokens stay wired."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HTML = (ROOT / "index.html").read_text(encoding="utf-8")
CSS = (ROOT / "css" / "app.css").read_text(encoding="utf-8")
APP = (ROOT / "js" / "app.js").read_text(encoding="utf-8")


class UiContractTests(unittest.TestCase):
    def test_required_ids_exist(self) -> None:
        for ident in (
            "host-label",
            "host-dot",
            "mode-edit",
            "mode-present",
            "btn-new",
            "btn-dup",
            "btn-open",
            "btn-undo",
            "btn-theme",
            "btn-share",
            "btn-notes",
            "btn-full",
            "btn-export",
            "btn-keys",
            "btn-skill",
            "skill",
            "skill-download",
            "skill-example",
            "keys-skill",
            "rail-toggle",
            "lib-search",
            "library",
            "outline",
            "points",
            "paper",
            "present-hud",
            "present-bar",
            "ring",
            "beat",
            "notes-tray",
            "conflict",
            "conflict-later",
            "rail-hide",
            "fold-outline",
            "fold-coverage",
            "status",
            "keys",
            "seq-add-card",
            "lb-card",
            "lb-link",
            "lb-full",
        ):
            self.assertIn(f'id="{ident}"', HTML, ident)
        self.assertIn('rel="icon"', HTML)
        self.assertIn("icons/app-icon.png", HTML)

    def test_design_tokens_exist(self) -> None:
        for token in (
            "--stage",
            "--paper",
            "--copper",
            "--font-ui",
            "--font-doc",
            "--rail",
            "--ease",
            "--move",
            "--move-slow",
        ):
            self.assertIn(token, CSS, token)

    def test_layout_landmarks(self) -> None:
        self.assertIn('class="topbar"', HTML)
        self.assertIn('class="insertbar"', HTML)
        self.assertIn('class="rail"', HTML)
        self.assertIn('class="paper"', HTML)
        self.assertIn('class="present-hud"', HTML)
        self.assertIn("cluster", HTML)
        self.assertIn("palette", HTML)

    def test_js_still_binds_new_chrome(self) -> None:
        for needle in (
            "present-hud",
            "TYPE_MARK",
            "toggleKeys",
            "toggleSkill",
            "addCardRow",
            "bindDropzone",
            "sanitizeHref",
            "dropzone",
            "renderCardHtml",
            "data-layout",
            "data-tone",
            "appendTones",
            ".palette [data-insert]",
            "cover-bar",
            "nextCopyTitle",
            "sameContent",
            "data-fold",
            "is-folded",
        ):
            self.assertIn(needle, APP, needle)

    def test_notes_tick_is_gone(self) -> None:
        self.assertNotIn("notes-tick", APP)
        self.assertNotIn("notes-tick", CSS)
        self.assertNotIn('id="story-title"', HTML)

    def test_tones_only_on_selected_block(self) -> None:
        self.assertIn(".tones { display: none", CSS)
        self.assertIn(".block.on-stage .tones", CSS)

    def test_header_stays_one_row(self) -> None:
        self.assertIn("flex-wrap: nowrap", CSS)

    def test_fold_and_handle_space(self) -> None:
        self.assertIn(".rail-card.is-folded .outline", CSS)
        self.assertIn("padding: 4px 48px 4px 8px", CSS)
        self.assertIn("margin: 10px 0 36px", CSS)

    def test_css_has_present_and_themes(self) -> None:
        self.assertIn('body.present .rail', CSS)
        self.assertIn('body[data-theme="paper"]', CSS)
        self.assertIn('body[data-theme="dusk"]', CSS)
        self.assertIn("@media (prefers-reduced-motion: reduce)", CSS)

    def test_glance_is_coverage_not_beat(self) -> None:
        self.assertIn('`${stats.covered} of ${stats.total}`', APP)
        self.assertIn('`Beat ${idx + 1}/${beats.length}`', APP)
        self.assertIn("#beat { display: none; }", CSS)

    def test_notes_and_coverage_sync(self) -> None:
        self.assertIn("notes-wrap", APP)
        self.assertIn("notes-lab", APP)
        self.assertIn("Speaker notes", APP)
        self.assertIn('data-go="${escapeHtml(blockId)}"', APP)
        self.assertIn(".point", CSS)

    def test_present_hug_and_title_stage(self) -> None:
        self.assertIn("body.present .app", CSS)
        self.assertIn("body.present .paper", CSS)
        self.assertIn("body.present .rail", CSS)
        self.assertIn("body.present .present-hud", CSS)
        self.assertIn("position: sticky", CSS)
        self.assertIn("padding: 0 6vw 88px", CSS)
        self.assertIn("margin: 0 -6vw", CSS)
        self.assertIn("grid-template-columns: 1fr minmax(0, 880px) 1fr", CSS)
        self.assertIn("justify-content: safe center", CSS)
        self.assertIn("flex: 0 0 auto", CSS)
        self.assertIn("body.present .block.on-stage", CSS)
        self.assertNotIn("opacity: 0.4", CSS)
        self.assertIn('.block.on-stage:not([data-type="title"])', CSS)
        self.assertIn('["title", "subtitle", "divider", "metric"]', APP)
        self.assertIn("body.present .status", CSS)

    def test_motion_system(self) -> None:
        for needle in (
            "@property --pct",
            "enter-block",
            "pop-in",
            "tray-up",
            "drop-center",
            "body.present .block",
            "body.is-boot .topbar",
            "markEnter",
            "setStatus",
            "is-flash",
            "is-enter",
            "frame-in",
            "dropzone",
            "toggleLightboxFullscreen",
            "lb-full",
            ".lightbox.is-fill",
            ":fullscreen",
            "paintLightboxImage",
            'replaceWith(img)',
            "data-src",
        ):
            self.assertTrue(needle in CSS or needle in APP or needle in HTML, needle)

    def test_no_inline_seq_styles(self) -> None:
        self.assertIsNone(re.search(r'id="seq-label"[^>]*style=', HTML))

    def test_card_layouts_are_styled(self) -> None:
        for needle in (
            'data-layout="split"',
            'data-layout="quote"',
            'data-layout="diagram"',
            'data-layout="compare"',
            'data-tone="ink"',
            ".card-cols",
            ".card-steps",
            ".card-quote",
        ):
            self.assertIn(needle, CSS, needle)


if __name__ == "__main__":
    unittest.main()
