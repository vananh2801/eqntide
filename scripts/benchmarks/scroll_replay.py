"""Replay scroll input on a dedicated X server. Requires python-xlib and psutil."""
import argparse
import collections
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time

from frame_pacing import distribution


def output_paths(output_dir, binary_name, renderer, case, hz, trial):
    stem = f'{binary_name}-{renderer}-{case}-{hz}-{trial}'
    return output_dir / f'{stem}.trace.json', output_dir / f'{stem}.json'


def traces(report):
    for _, bucket in sorted(report['buckets'].items(), key=lambda pair: int(pair[0])):
        yield from bucket.get('traces', [])


def summarize(report, start, end, kind, expected, moving, gpu):
    counts = collections.Counter()
    data = collections.defaultdict(list)
    positions, paints, pending, steps = [], [], [], []
    for second, bucket in report['buckets'].items():
        if start <= int(second) < end:
            counts.update(bucket['counts'])
    if counts['trace-truncated']:
        raise ValueError('truncated traces')
    for row in traces(report):
        stamp = row['elapsed_us']
        if not start <= stamp / 1e6 < end:
            continue
        label = row['kind']
        if label == kind:
            positions.append(row['detail']['offset'])
        if label == 'wheel-step':
            steps.append(row['detail'][1])
            pending.append(stamp)
        if label == 'paint-present':
            paints.append(stamp)
            data['latency'].extend(stamp - prior for prior in pending)
            pending.clear()
        if row['duration_us']:
            data[label].append(row['duration_us'])
    if len(steps) != len(expected) or any(x*y <= 0 for x, y in zip(steps, expected)):
        raise ValueError(f'interrupted input {len(steps)} vs {len(expected)}')
    travel = sum(abs(x-y) for x, y in zip(positions, positions[1:]))
    if moving and travel == 0:
        raise ValueError('no travel')
    if expected and not positions:
        raise ValueError('missing target')
    if not moving and travel > 1:
        raise ValueError('unexpected motion')
    data['interval'] = [y-x for x, y in zip(paints, paints[1:])]
    return dict(counts=counts, travel=round(travel, 2), received=len(steps),
                gpu_device_percent=statistics.mean(gpu) if gpu else None,
                timings={key: distribution(values) for key, values in data.items()})


def run(args, case, trial):
    import psutil
    from Xlib import X, display
    from Xlib.ext import xtest
    server = display.Display()
    root = server.screen().root
    if any(win.get_wm_name() for win in root.query_tree().children):
        raise RuntimeError('Use a private empty X server')
    with tempfile.TemporaryDirectory() as directory:
        profile = Path(directory)
        report = profile / 'trace.json'
        env = dict(os.environ, XDG_DATA_HOME=directory+'/data', XDG_CONFIG_HOME=directory+'/config')
        process = subprocess.Popen([args.binary, '--'+args.renderer],
                                   env=dict(env, EQNTIDE_IDLE_REPORT=str(report), EQNTIDE_SCROLL_FIXTURE="1"))
        try:
            def checkpoint():
                time.sleep(.45)
                report.unlink(missing_ok=True)
                subprocess.run([args.binary, '--idle-report'], env=env, check=True, timeout=5)
                for _ in range(100):
                    if report.exists():
                        return json.loads(report.read_text())
                    time.sleep(.04)
                raise RuntimeError('checkpoint timeout')

            for _ in range(100):
                windows = [win for win in root.query_tree().children
                           if 'EqnTide' in (win.get_wm_name() or '')
                           and win.get_attributes().map_state == X.IsViewable]
                if windows:
                    break
                time.sleep(.1)
            window, = windows
            window.set_input_focus(X.RevertToParent, X.CurrentTime)
            server.sync()
            first = checkpoint()
            state = [b['state'] for b in first['buckets'].values() if b['state']][-1]
            scale = state['pixels_per_point']

            def latest(blob, label):
                samples = [row['detail'] for row in traces(blob) if row['kind'] == label]
                if not samples:
                    raise ValueError(f'No {label} in checkpoint. Check focus and viewport geometry.')
                return samples[-1]

            def move(x, y):
                point = root.translate_coords(window, round(x*scale), round(y*scale))
                xtest.fake_input(server, X.MotionNotify, x=point.x, y=point.y)
                server.sync()
                time.sleep(.09)

            def button(number):
                if server.get_input_focus().focus != window:
                    raise RuntimeError('lost focus')
                xtest.fake_input(server, X.ButtonPress, number)
                xtest.fake_input(server, X.ButtonRelease, number)
                server.flush()

            kind = case.split('-')[0]+'-view'
            if kind in ('dropdown-view', 'shortcuts-view'):
                move(*latest(first, 'settings-button'))
                button(1)
                time.sleep(.3)
                move(100, 280)
                for _ in range(15):
                    button(5)
                    time.sleep(.04)
                time.sleep(.5)
                if kind == 'dropdown-view':
                    move(*latest(checkpoint(), 'category-button'))
                    button(1)
            elif case != 'palette-fit':
                move(34, 465)
                button(1)
            view = latest(checkpoint(), kind)
            left, top, right, bottom = view['rect']
            move((left+right)/2, (top+bottom)/2)
            moving = case.endswith('moving')
            if (case.endswith('fit')) != (view['max'] == 0):
                raise ValueError(view)
            if moving or case.endswith('end'):
                steps = 6 if kind == 'shortcuts-view' else max(1, round(view['max']/160))
                for _ in range(steps if moving else 30):
                    button(5)
                    time.sleep(.03)
            time.sleep(args.settle)
            anchor = checkpoint()
            view = latest(anchor, kind)
            if moving and not 0 < view['offset'] < view['max']:
                raise ValueError(f'calibrate motion first: {view}')
            if case.endswith('end') and abs(view['max']-view['offset']) > 1:
                raise ValueError('end not reached')
            print(case, view, flush=True)
            origin = anchor['start_unix_seconds']
            start = int(time.time()-origin)+1
            time.sleep(max(0, origin+start-time.time()))
            proc = psutil.Process(process.pid)

            def cpu():
                times = proc.cpu_times()
                return times.user + times.system

            before = cpu()
            gpu, expected = [], []
            begin = time.monotonic()
            for index in range(args.seconds*args.hz):
                up = (index//(1 if kind == 'dropdown-view' else 2))%2 == 0 if moving else not case.endswith('end')
                if moving and kind == 'shortcuts-view':
                    up = (index // args.hz) % 2 == 1
                expected.extend([1 if up else -1] * args.events_per_step)
                button(4 if up else 5)
                if args.gpu:
                    gpu.append(int(args.gpu.read_text()))
                time.sleep(max(0, begin+(index+1)/args.hz-time.monotonic()))
            elapsed = time.monotonic()-begin
            spent = cpu()-before
            time.sleep(args.settle)
            final = checkpoint()
            trace_path, result_path = output_paths(
                args.output, args.binary.name, args.renderer, case, args.hz, trial
            )
            trace_path.write_text(json.dumps(final))
            end = start+args.seconds
            result = summarize(final, start, end, kind, expected, moving, gpu)
            recovery = summarize(final, end+1, end+args.settle, kind, [], False, [])
            adapter = (profile/'data/eqntide/logs/desktop_gpu.log').read_text().strip()
            result.update(cpu=100*spent/elapsed, seconds=elapsed, adapter=adapter,
                          gpu_source=str(args.gpu) if args.gpu else None, case=case,
                          viewport=state['viewport'], scale=scale, recovery=recovery,
                          sha256=hashlib.sha256(args.binary.read_bytes()).hexdigest())
            result_path.write_text(json.dumps(result, indent=2))
            print(result_path, result['cpu'], result['travel'], flush=True)
        finally:
            process.terminate()
            process.wait(timeout=5)
            server.close()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--renderer', choices=['wgpu','vsync','software','glow'], default='wgpu')
    parser.add_argument('--cases', default='palette-moving,dropdown-moving')
    parser.add_argument('--seconds', type=int, default=30)
    parser.add_argument('--settle', type=int, default=5)
    parser.add_argument('--hz', type=int, default=10)
    parser.add_argument('--repetitions', type=int, default=3)
    parser.add_argument('--events-per-step', type=int, default=1)
    parser.add_argument('--gpu', type=Path)
    parser.add_argument('--compare', type=Path, help='Alternate two builds on the same display')
    options = parser.parse_args()
    allowed = {'palette-fit', 'shortcuts-moving'} | {f'{kind}-{mode}' for kind in ('palette','dropdown')
                                 for mode in ('start','end','moving')}
    if set(options.cases.split(',')) - allowed:
        parser.error('unknown workload')
    if min(options.seconds, options.repetitions, options.hz, options.events_per_step) < 1 or options.settle < 2:
        parser.error('positive counts and at least two seconds of recovery required')
    options.binary = options.binary.resolve()
    options.output.mkdir(exist_ok=True, parents=True)
    builds = [options.binary]
    if options.compare:
        builds.append(options.compare.resolve())
        if builds[0].name == builds[1].name:
            parser.error('use distinct binary names')
    for repetition in range(options.repetitions):
        for workload in options.cases.split(','):
            for binary in (reversed(builds) if repetition % 2 else builds):
                options.binary = binary
                run(options, workload, repetition)
