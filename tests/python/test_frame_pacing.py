"""Frame work and native presentation trace fixtures."""

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'scripts/benchmarks'))
from frame_pacing import distribution, summarize


class FramePacingTests(unittest.TestCase):
    def test_budget_counts_and_nearest_rank(self):
        values = [1000] * 17 + [7000, 9000, 17000]
        result = distribution(reversed(values))
        self.assertEqual(result['p95_ms'], 9.0)
        self.assertEqual(result['median_ms'], 1.0)
        self.assertEqual(result['over_budget'], {'60': 1, '120': 2, '144': 3})
        self.assertIsNone(distribution([]))

    def test_bucket_boundaries_and_coalesced_wheels(self):
        report = {'buckets': {
            '0': {'counts': {'ui-pass': 100}},
            '2': {'counts': {'paint-present': 1}, 'traces': [
                dict(kind='paint-present', elapsed_us=2001000, duration_us=200)]},
            '1': {'counts': {'ui-pass': 2}, 'traces': [
                dict(kind='input-wheel', elapsed_us=1998000),
                dict(kind='input-wheel', elapsed_us=1999000)]},
        }}
        result = summarize(report, 1, 3)
        self.assertEqual(result['counts']['ui-pass'], 2)
        self.assertEqual(result['timings']['wheel-to-next-paint']['median_ms'], 2.5)
        self.assertIsNone(result['timings']['frame-work'])
        self.assertEqual(summarize(report, 1, 2)['unpaired_wheel_events'], 2)

    def test_truncation_is_visible(self):
        report = {'buckets': {'1': {'counts': {'trace-truncated': 2}}}}
        self.assertTrue(summarize(report)['possibly_truncated'])
