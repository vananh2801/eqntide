"""Acceptance checks for paired native TikZ runs."""
import unittest

from scripts.benchmarks.tikz_replay import check_pair, metrics


class TikzReplayTests(unittest.TestCase):
    def test_unequal_replays_are_rejected(self):
        run = dict(lines=1000, renderer="software", viewport=[900, 600], scale=1,
                   texture=3456, zoom=1.6, pan=60, travel=400, interrupted=False,
                   inserted=5, wheels=32)
        check_pair(run, run)
        for field, bad in dict(inserted=4, wheels=15, travel=200, pan=0,
                               interrupted=True, scale=2, texture=100).items():
            with self.subTest(field=field), self.assertRaises(ValueError):
                check_pair(run, {**run, field: bad})

    def test_separate_input_and_frame_intervals(self):
        samples = [dict(kind=kind, elapsed_us=timestamp, duration_us=0)
                   for kind, timestamp in [("tikz-frame", 10), ("input-keyboard", 15),
                                           ("input-keyboard", 17), ("tikz-frame", 30)]]
        self.assertEqual(metrics(samples), {"interval": [1, 20, 20], "input_to_ui": [1, 15, 15]})

    def test_preview_metrics_keep_tex_compile_separate_from_prepare_and_upload(self):
        samples = [
            dict(kind="tikz-compile", elapsed_us=100, duration_us=50000),
            dict(kind="tikz-decode", elapsed_us=110, duration_us=1200),
            dict(kind="tikz-prepare", elapsed_us=120, duration_us=900),
            dict(kind="tikz-upload", elapsed_us=130, duration_us=250),
        ]
        self.assertEqual(
            metrics(samples),
            {
                "tikz-compile": [1, 50000, 50000],
                "tikz-decode": [1, 1200, 1200],
                "tikz-prepare": [1, 900, 900],
                "tikz-upload": [1, 250, 250],
            },
        )
