"""Summarize bounded EQNTIDE_IDLE_REPORT samples without inferring display timestamps."""

import argparse
from collections import Counter, defaultdict
import json
import math
from pathlib import Path
import statistics


def distribution(samples_us):
    """Report nearest-rank p95 and count work exceeding each nominal refresh budget."""
    ordered = sorted(samples_us)
    if not ordered:
        return None
    return {
        'count': len(ordered),
        'median_ms': statistics.median(ordered) / 1000,
        'p95_ms': ordered[math.ceil(len(ordered) * .95) - 1] / 1000,
        'over_budget': {str(hz): sum(value * hz > 1_000_000 for value in ordered)
                        for hz in (60, 120, 144)},
    }


def summarize(report, start=0, end=None):
    """Use complete second buckets so counts and traces cover the same interval."""
    counts = Counter()
    samples = defaultdict(list)
    pending = []
    truncated = False
    for second, bucket in sorted(report['buckets'].items(), key=lambda item: int(item[0])):
        if int(second) < start or (end is not None and int(second) >= end):
            continue
        counts.update(bucket['counts'])
        traces = bucket.get('traces', [])
        # Older builds capped traces silently.
        truncated |= len(traces) >= report.get("trace_limit", 512) or bool(bucket['counts'].get('trace-truncated'))
        for item in traces:
            kind = item['kind']
            if kind == 'input-wheel':
                pending.append(item['elapsed_us'])
            elif kind == 'paint-present':
                samples['wheel-to-next-paint'].extend(item['elapsed_us'] - stamp for stamp in pending)
                pending.clear()
            if kind in ('ui-work', 'frame-work', 'equation-render', 'paint-present'):
                samples[kind].append(item['duration_us'])
    return {
        'counts': {key: counts[key] for key in (
            'ui-pass', 'input-wheel', 'paint-present', 'unchanged-ui', 'cached-exposure',
            'tessellate', 'software-raster', 'software-buffer-reused', 'redraw-coalesced',
            'preference-flush') if key in counts},
        'possibly_truncated': truncated,
        'unpaired_wheel_events': len(pending),
        'timings': {kind: distribution(samples[kind]) for kind in (
            'ui-work', 'frame-work', 'equation-render', 'paint-present', 'wheel-to-next-paint')},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('report', type=Path)
    parser.add_argument('--renderer', required=True, choices=['wgpu', 'vsync', 'software', 'glow'])
    parser.add_argument('--workload', required=True)
    parser.add_argument('--start', type=int, default=0, help='First included second')
    parser.add_argument('--end', type=int, help='First excluded second')
    args = parser.parse_args()
    if args.start < 0 or (args.end is not None and args.end <= args.start):
        parser.error('Expected a non-empty interval starting at or after zero')
    result = summarize(json.loads(args.report.read_text()), args.start, args.end)
    print(json.dumps(dict(renderer=args.renderer, workload=args.workload, **result), indent=2))


if __name__ == '__main__':
    main()
