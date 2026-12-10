"""Summarize verified native benchmark repetitions without hiding invalid samples."""

import argparse
import json
from pathlib import Path
import statistics

from idle_metrics import annotate_diagnostics, export_json
from desktop_idle import DEFAULT_CASES


def summarize(paths):
    cases = {}
    invalid = []
    binaries = set()
    harnesses = set()
    for directory in paths:
        resources = json.loads((directory / 'resources.json').read_text())
        if (directory / 'diagnostics.json').exists():
            annotate_diagnostics(resources, json.loads((directory / 'diagnostics.json').read_text()))
        binaries.add(resources['sha256'])
        harnesses.add(json.dumps(resources.get('harness_sha256'), sort_keys=True))
        for sample in resources['runs']:
            if sample['invalid']:
                invalid.append({'directory': str(directory), 'case': sample['case'],
                                'repetition': sample['repetition'], 'reasons': sample['invalid']})
                continue
            cases.setdefault(sample['case'], []).append(sample)
    summary = {}
    for name, samples in cases.items():
        values = [sample['cpu_core_mean'] for sample in samples]
        summary[name] = {'valid_repetitions': len(samples),
                         'cpu_core_median': statistics.median(values),
                         'cpu_core_min': min(values), 'cpu_core_max': max(values),
                         'disk_write_bytes': sum(sample['disk_write_bytes'] for sample in samples),
                         'character_write_bytes': sum(row.get('character_write_bytes', 0) for sample in samples for row in sample.get('samples', [])),
                         'write_calls': sum(row.get('write_calls', 0) for sample in samples for row in sample.get('samples', [])),
                         'preferences_checked': sum('preferences' in sample for sample in samples),
                         'preferences_changed': sum(sample['preferences']['before'] != sample['preferences']['after'] for sample in samples if 'preferences' in sample),
                         'preference_flushes': sum(sample.get('diagnostic_counts', {}).get('preference-flush', 0) for sample in samples),
                         'ui_passes_per_second': [sample.get('diagnostic_counts', {}).get('ui-pass', 0) / max(1, sample.get('diagnostic_seconds', 0)) for sample in samples],
                         'paint_present_per_second': [sample.get('diagnostic_counts', {}).get('paint-present', 0) / max(1, sample.get('diagnostic_seconds', 0)) for sample in samples],
                         'counts': [sample.get('diagnostic_counts', {}) for sample in samples]}
    return {'binaries': sorted(binaries), 'harnesses': sorted(harnesses), 'cases': summary, 'invalid_samples': invalid}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--before', type=Path, nargs='+', required=True)
    parser.add_argument('--after', type=Path, nargs='+', required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--cases', help='Expected cases; defaults to the complete native matrix')
    arguments = parser.parse_args()
    before, after = summarize(arguments.before), summarize(arguments.after)
    result = {'cpu_normalization': '100 percent = one logical CPU', 'before': before, 'after': after}
    arguments.output.mkdir(parents=True, exist_ok=True)
    export_json(arguments.output / 'comparison.json', result)
    lines = ['| Case | Baseline CPU/core | Fixed CPU/core | UI/s before/after | Paint/s before/after | Valid repetitions before/after | Disk bytes before/after |',
             '| --- | ---: | ---: | ---: | ---: | ---: | ---: |']
    expected = arguments.cases.split(',') if arguments.cases else DEFAULT_CASES
    complete = (all(name in before['cases'] and name in after['cases'] for name in expected)
                and before['harnesses'] == after['harnesses'] and 'null' not in before['harnesses'])
    for name in sorted(set(before['cases']) | set(after['cases'])):
        prior, current = before['cases'].get(name), after['cases'].get(name)
        if prior is None or current is None:
            complete = False
            continue
        complete &= prior['valid_repetitions'] >= 3 and current['valid_repetitions'] >= 3
        lines.append(f"| {name} | {prior['cpu_core_median']:.2f}% | {current['cpu_core_median']:.2f}% | "
                     f"{statistics.median(prior['ui_passes_per_second']):.2f}/{statistics.median(current['ui_passes_per_second']):.2f} | "
                     f"{statistics.median(prior['paint_present_per_second']):.2f}/{statistics.median(current['paint_present_per_second']):.2f} | "
                     f"{prior['valid_repetitions']}/{current['valid_repetitions']} | "
                     f"{prior['disk_write_bytes']}/{current['disk_write_bytes']} |")
    (arguments.output / 'comparison.md').write_text('\n'.join(lines) + '\n')
    print('\n'.join(lines))
    if not complete:
        raise SystemExit('Incomplete comparison: each case needs three valid before/after repetitions')


if __name__ == '__main__':
    main()
