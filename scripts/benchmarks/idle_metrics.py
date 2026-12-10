"""Monotonic Linux resource accounting, independent of native input automation."""

from dataclasses import dataclass
import hashlib
import json
import math
import tempfile
import os
from pathlib import Path
import time


@dataclass
class Snapshot:
    elapsed: float
    ticks: int
    io: dict
    scheduled: int
    threads: dict


def read_task(directory):
    fields = (directory / 'stat').read_text().rsplit(')', 1)[1].split()
    io = dict((name, int(value)) for name, value in
              (line.split(':') for line in (directory / 'io').read_text().splitlines()))
    return {
        'name': (directory / 'comm').read_text().strip(),
        'ticks': int(fields[11]) + int(fields[12]),
        'io': io,
        'scheduled': int((directory / 'schedstat').read_text().split()[2]),
    }


def snapshot(pid):
    directory = Path('/proc') / str(pid)
    threads = {}
    for task in (directory / 'task').iterdir():
        try:
            threads[task.name] = read_task(task)
        except FileNotFoundError:
            continue
    process = read_task(directory)
    return Snapshot(time.monotonic(), process['ticks'], process['io'],
                    process['scheduled'], threads)


def difference(before, after, ticks_per_second=None):
    ticks_per_second = ticks_per_second or os.sysconf('SC_CLK_TCK')
    duration = after.elapsed - before.elapsed
    if duration <= 0:
        raise ValueError('Samples must advance monotonic time')
    threads = {}
    for task, current in after.threads.items():
        if task in before.threads:
            prior = before.threads[task]
            threads[task] = {
                'name': current['name'],
                'cpu_core_percent': 100 * (current['ticks'] - prior['ticks']) / ticks_per_second / duration,
                'scheduled': current['scheduled'] - prior['scheduled'],
            }
    return {
        'seconds': duration,
        'cpu_core_percent': 100 * (after.ticks - before.ticks) / ticks_per_second / duration,
        'disk_write_bytes': after.io['write_bytes'] - before.io['write_bytes'],
        'character_write_bytes': after.io['wchar'] - before.io['wchar'],
        'write_calls': after.io['syscw'] - before.io['syscw'],
        'read_bytes': after.io['read_bytes'] - before.io['read_bytes'],
        'threads': threads,
    }


def fingerprint(path):
    try:
        status = path.stat()
        return {'inode': status.st_ino, 'mtime_ns': status.st_mtime_ns,
                'sha256': hashlib.sha256(path.read_bytes()).hexdigest()}
    except FileNotFoundError:
        return None

def export_json(path, value):
    with tempfile.NamedTemporaryFile(mode='w', dir=path.parent, delete=False) as staged:
        json.dump(value, staged, indent=2)
        temporary = Path(staged.name)
    try:
        temporary.replace(path)
    finally:
        temporary.unlink(missing_ok=True)



def annotate_diagnostics(resources, diagnostics):
    origin = diagnostics['start_unix_seconds'] - resources['wall_to_monotonic']
    for run in resources['runs']:
        counts = {}
        states = []
        complete_seconds = max(0, math.floor(run['end'] - origin) - math.ceil(run['start'] - origin))
        for second, bucket in diagnostics['buckets'].items():
            started = origin + int(second)
            if run['start'] <= started and started + 1 <= run['end']:
                for label, count in bucket['counts'].items():
                    counts[label] = counts.get(label, 0) + count
                if bucket['state'] is not None:
                    states.append(bucket['state'])
        run['diagnostic_counts'] = counts
        run['diagnostic_seconds'] = complete_seconds
        run['state_examples'] = states[:1] + states[-1:]
        if counts.get('input-keyboard', 0) or counts.get('input-mouse', 0):
            if 'Unexpected keyboard/button input' not in run['invalid']:
                run['invalid'].append('Unexpected keyboard/button input')
        if run['case'].startswith('wheel:'):
            expected_wheels = complete_seconds * run.get('wheel_hz', 10)
            delivered_wheels = counts.get('input-wheel', 0)
            if not complete_seconds or not .8 * expected_wheels <= delivered_wheels <= 1.2 * expected_wheels:
                run['invalid'].append('Native wheel delivery does not match requested cadence')
            palettes = [state.get('palette') for state in states]
            mode = run['case'].split(':')[1]
            if not palettes or any(not palette for palette in palettes):
                run['invalid'].append('Missing palette geometry observations')
            elif mode == 'fit' and any(palette['max_offset'] != 0 or palette['offset'] != 0 for palette in palettes):
                run['invalid'].append('Fitting palette did not fit')
            elif mode == 'left' and any(palette['max_offset'] <= 0 or palette['offset'] != 0 for palette in palettes):
                run['invalid'].append('Left boundary fixture was not clamped')
            elif mode == 'right' and any(palette['max_offset'] <= 0 or abs(palette['offset'] - palette['max_offset']) > .1 for palette in palettes):
                run['invalid'].append('Right boundary fixture was not clamped')
            elif mode == 'moving' and any(not 0 < palette['offset'] < palette['max_offset'] for palette in palettes):
                run['invalid'].append('Moving fixture reached a boundary')
        if run['case'] == 'empty' and any(state['source'] for state in states):
            run['invalid'].append('Empty fixture contains text')
        if run['case'] == 'formula' and any(state['source'] != r'\frac{x+1}{2}' or state['draft_dirty'] for state in states):
            run['invalid'].append('Formula fixture was not rendered from expected source')
    return resources
