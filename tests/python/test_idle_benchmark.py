"""Resource fixture tests do not require a native desktop or uinput access."""

from pathlib import Path
import sys
import json
import os
from unittest.mock import patch
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts/benchmarks'))
from idle_metrics import Snapshot, annotate_diagnostics, difference, fingerprint
from summarize_idle import summarize
from native_input import exclusive_input


class IdleMetricsTests(unittest.TestCase):
    def test_core_normalization_does_not_confuse_ipc_and_disk(self):
        before = Snapshot(10, 200, {'write_bytes': 0, 'wchar': 100, 'syscw': 4, 'read_bytes': 0}, 0, {})
        after = Snapshot(12, 300, {'write_bytes': 0, 'wchar': 5000, 'syscw': 1000, 'read_bytes': 0}, 0, {})
        result = difference(before, after, 100)
        self.assertEqual(result['cpu_core_percent'], 50)
        self.assertEqual(result['disk_write_bytes'], 0)
        self.assertEqual(result['character_write_bytes'], 4900)
        self.assertEqual(result['write_calls'], 996)

    def test_thread_deltas_ignore_new_threads_without_a_baseline(self):
        before = Snapshot(10, 0, dict(write_bytes=0, wchar=0, syscw=0, read_bytes=0), 0,
                          {'1': dict(name='ui', ticks=20, scheduled=3)})
        after = Snapshot(11, 10, before.io, 0,
                         {'1': dict(name='ui', ticks=30, scheduled=8),
                          '2': dict(name='worker', ticks=4, scheduled=1)})
        self.assertEqual(difference(before, after, 100)['threads'],
                         {'1': dict(name='ui', cpu_core_percent=10, scheduled=5)})

    def test_fingerprint_detects_atomic_replacement_of_identical_content(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'settings.json'
            self.assertIsNone(fingerprint(path))
            path.write_text('{}')
            before = fingerprint(path)
            replacement = path.with_suffix('.tmp')
            replacement.write_text('{}')
            replacement.replace(path)
            after = fingerprint(path)
            self.assertEqual(before['sha256'], after['sha256'])
            self.assertNotEqual(before['inode'], after['inode'])

    def test_quiet_seconds_remain_in_event_rate_denominator(self):
        resources = {'wall_to_monotonic': 100, 'runs': [
            {'start': 10.2, 'end': 14.2, 'case': 'hover', 'invalid': []}]}
        diagnostics = {'start_unix_seconds': 110, 'buckets': {
            '1': {'counts': {'ui-pass': 2}, 'state': None},
            '3': {'counts': {'ui-pass': 2}, 'state': None}}}
        annotate_diagnostics(resources, diagnostics)
        sample = resources['runs'][0]
        self.assertEqual(sample['diagnostic_seconds'], 3)
        self.assertEqual(sample['diagnostic_counts']['ui-pass'], 4)

    def test_invalid_sample_order_is_rejected(self):
        sample = Snapshot(10, 0, {}, 0, {})
        with self.assertRaises(ValueError):
            difference(sample, sample, 100)


class IdleSummaryTests(unittest.TestCase):
    def test_invalid_samples_are_retained_but_excluded_from_the_comparison(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            resources = {'sha256': 'fixture', 'runs': [
                {'case': 'empty', 'repetition': 0, 'cpu_core_mean': 100,
                 'disk_write_bytes': 4096, 'invalid': ['Unexpected input']},
                {'case': 'empty', 'repetition': 1, 'cpu_core_mean': 2,
                 'disk_write_bytes': 0, 'invalid': []},
                {'case': 'empty', 'repetition': 2, 'cpu_core_mean': 4,
                 'disk_write_bytes': 0, 'invalid': []},
            ]}
            (root / 'resources.json').write_text(json.dumps(resources))
            result = summarize([root])
            self.assertEqual(result['cases']['empty']['cpu_core_median'], 3)
            self.assertEqual(result['cases']['empty']['disk_write_bytes'], 0)
            self.assertEqual(result['cases']['empty']['valid_repetitions'], 2)
            self.assertEqual(len(result['invalid_samples']), 1)


@unittest.skipUnless(sys.platform == 'linux', 'Linux native input ownership')
class NativeInputLockTests(unittest.TestCase):
    def test_another_controller_is_rejected_before_creating_a_window(self):
        with tempfile.TemporaryDirectory() as directory:
            with patch.dict(os.environ, {'XDG_RUNTIME_DIR': directory}):
                with exclusive_input():
                    with self.assertRaisesRegex(RuntimeError, 'already owns'):
                        with exclusive_input():
                            self.fail('Concurrent controller acquired input')
                with exclusive_input():
                    pass

class WheelDeliveryTests(unittest.TestCase):
    def fixture(self, delivered, offset=0, maximum=0, mode='fit'):
        resources = {'wall_to_monotonic': 100, 'runs': [
            {'start': 10, 'end': 12, 'case': 'wheel:' + mode, 'wheel_hz': 10,
             'invalid': []}]}
        diagnostics = {'start_unix_seconds': 110, 'buckets': {
            str(second): {'counts': {'input-wheel': delivered, 'ui-pass': 20},
                          'state': {'palette': {'offset': offset, 'max_offset': maximum}}}
            for second in range(2)}}
        annotate_diagnostics(resources, diagnostics)
        return resources['runs'][0]

    def test_verified_wheel_delivery_accepts_fitting_and_both_boundaries(self):
        self.assertEqual(self.fixture(10)['invalid'], [])
        self.assertEqual(self.fixture(10, 0, 100, 'left')['invalid'], [])
        self.assertEqual(self.fixture(10, 100, 100, 'right')['invalid'], [])

    def test_missing_delivery_cannot_be_mistaken_for_low_cpu(self):
        self.assertIn('Native wheel delivery does not match requested cadence',
                      self.fixture(0)['invalid'])

    def test_wrong_geometry_and_moving_control_at_edge_are_rejected(self):
        self.assertIn('Fitting palette did not fit', self.fixture(10, 0, 100)['invalid'])
        self.assertIn('Right boundary fixture was not clamped',
                      self.fixture(10, 20, 100, 'right')['invalid'])
        self.assertIn('Moving fixture reached a boundary',
                      self.fixture(10, 0, 100, 'moving')['invalid'])
