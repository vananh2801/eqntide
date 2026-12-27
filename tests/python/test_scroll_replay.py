"""Regression tests for scroll workload admission and measurement scope."""

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'scripts/benchmarks'))
from scroll_replay import output_paths, summarize


class ScrollReplayTests(unittest.TestCase):
    def sample(self, positions=(0, 3, 0), wheel=1, truncated=False):
        rows = [dict(kind='wheel-step', detail=[0, wheel])]
        rows.extend(dict(kind='palette-view', detail={'offset': offset}) for offset in positions)
        for index, row in enumerate(rows):
            row.update(elapsed_us=index, duration_us=0)
        bucket = dict(traces=rows, counts={'trace-truncated': int(truncated)})
        return summarize({'buckets': {'0': bucket}}, 0, 1, 'palette-view', [1], True, [])

    def test_round_trip_and_unavailable_gpu(self):
        result = self.sample()
        self.assertEqual(result['travel'], 6)
        self.assertIsNone(result['gpu_device_percent'])

    def test_reject_stationary_interrupted_and_truncated_samples(self):
        for kwargs in [dict(positions=(1, 1)), dict(wheel=-1), dict(truncated=True)]:
            with self.subTest(kwargs=kwargs), self.assertRaises(ValueError):
                self.sample(**kwargs)

    def test_output_paths_preserve_dotted_binary_names(self):
        out_dir = Path('/tmp/scroll-results')
        for binary_name in ('eqntide-1.15.0', 'after.bin'):
            with self.subTest(binary_name=binary_name):
                first_trace, first_json = output_paths(
                    out_dir, binary_name, 'wgpu', 'palette-moving', 10, 0
                )
                second_trace, second_json = output_paths(
                    out_dir, binary_name, 'wgpu', 'dropdown-moving', 10, 1
                )
                self.assertEqual(
                    first_trace,
                    out_dir / f'{binary_name}-wgpu-palette-moving-10-0.trace.json',
                )
                self.assertEqual(
                    first_json,
                    out_dir / f'{binary_name}-wgpu-palette-moving-10-0.json',
                )
                self.assertNotEqual(first_trace, second_trace)
                self.assertNotEqual(first_json, second_json)
