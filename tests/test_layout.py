# -*- coding: utf-8 -*-
"""Prüft das zentrale Overlay-Layout ohne Windows und ohne Bildschirm.

Aufruf:  python -m unittest tests.test_layout  (oder python tests/test_layout.py)
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

import wallura_layout as layout  # noqa: E402

ALL_ON = {
    "notch": {"on": True, "monitor": 0},
    "bar": {"on": True, "side": "Aus", "monitor": 0},
    "desk": {"clock": True, "date": True, "text": "Wallura", "pos": "Unten mitte"},
    "widgets": {"music": True, "battery": True, "ping": True, "clock_style": "Gestapelt"},
}

SCREENS = {
    "1280x720": (0, 0, 1280, 720),
    "1920x1080": (0, 0, 1920, 1080),
    "2560x1440": (0, 0, 2560, 1440),
    "3840x2160": (0, 0, 3840, 2160),
    "1080x1920 (Hochformat)": (0, 0, 1080, 1920),
}


def work_area(rect, taskbar=40):
    """Arbeitsbereich: unten die Windows-Leiste abziehen (wie rcWork)."""
    x, y, w, h = rect
    return (x, y, w, max(120, h - taskbar))


class LayoutTests(unittest.TestCase):
    def test_no_overlap_and_inside_work_area(self):
        for name, screen in SCREENS.items():
            for scale in (1.0, 1.25, 1.5, 2.0):
                with self.subTest(screen=name, scale=scale):
                    area = layout.monitor_area(work_area(screen))
                    placed = layout.layout_for(ALL_ON, area, scale=scale)
                    self.assertEqual(set(placed), {"notch", "bar", "desk", "music",
                                                   "battery", "ping", "clock"})
                    for key, rect in placed.items():
                        self.assertTrue(rect.inside(area),
                                        f"{key} liegt außerhalb von {area}: {rect}")
                    keys = sorted(placed)
                    for i, first in enumerate(keys):
                        for second in keys[i + 1:]:
                            self.assertFalse(
                                placed[first].intersects(placed[second]),
                                f"{name} @ {scale}: {first} {placed[first]} "
                                f"überschneidet {second} {placed[second]}")

    def test_taskbar_offsets_are_respected(self):
        """Ein Monitor rechts oben (wie ein zweiter Bildschirm) verschiebt alles mit."""
        area = layout.monitor_area((1920, -200, 1280, 800))
        placed = layout.layout_for(ALL_ON, area, scale=1.5)
        for key, rect in placed.items():
            self.assertTrue(rect.inside(area), f"{key} {rect} außerhalb {area}")
        values = list(placed.values())
        for i, first in enumerate(values):
            for second in values[i + 1:]:
                self.assertFalse(first.intersects(second))

    def test_side_taskbar_and_portrait(self):
        cfg = {
            "notch": {"on": True, "monitor": 0},
            "bar": {"on": True, "side": "Links", "monitor": 0},
            "desk": {"clock": True, "pos": "Unten links"},
            "widgets": {"music": True, "battery": True, "ping": True, "clock_style": "Nur Uhrzeit"},
        }
        area = layout.monitor_area((0, 0, 1080, 1920))
        placed = layout.layout_for(cfg, area, scale=1.25)
        for rect in placed.values():
            self.assertTrue(rect.inside(area))
        values = list(placed.values())
        for i, first in enumerate(values):
            for second in values[i + 1:]:
                self.assertFalse(first.intersects(second))

    def test_desk_moves_away_from_bottom_bar(self):
        cfg = dict(ALL_ON)
        cfg["desk"] = dict(ALL_ON["desk"], pos="Unten mitte")
        area = layout.monitor_area((0, 0, 1280, 680))
        placed = layout.layout_for(cfg, area)
        self.assertFalse(placed["desk"].intersects(placed["bar"]))
        self.assertFalse(placed["desk"].intersects(placed["notch"]))

    def test_single_element_keeps_its_anchor(self):
        cfg = {"widgets": {"ping": True}}
        area = layout.monitor_area((0, 0, 1920, 1040))
        placed = layout.layout_for(cfg, area)
        self.assertEqual(placed["ping"].as_tuple(), (1920 - 200 - 16, 16, 200, 60))

    def test_scale_changes_sizes_and_gap(self):
        self.assertEqual(layout.scale_px(16, 1.5), 24)
        self.assertEqual(layout.scale_px(16, 1.0), 16)
        self.assertEqual(layout.gap_px(1.25), 20)

    def test_tiny_area_still_returns_rectangles_inside(self):
        area = layout.monitor_area((0, 0, 800, 480))
        placed = layout.layout_for(ALL_ON, area, scale=2.0)
        for key, rect in placed.items():
            self.assertTrue(rect.inside(area), f"{key} {rect} außerhalb {area}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
