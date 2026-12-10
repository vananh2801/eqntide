"""Replay native KDE Wayland scenarios and measure the production desktop process."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import signal
import shutil
import statistics
import subprocess
import tempfile
import time

from idle_metrics import annotate_diagnostics, difference, export_json, fingerprint, snapshot
from native_input import NativeInput, exclusive_input, kwin

ROOT = Path(__file__).resolve().parents[2]
CATEGORIES = ['Fractions', 'Scripts', 'Fences', 'Integrals', 'SumsAndBigOps',
              'MatricesAndBoxes', 'AccentsAndBars', 'Functions',
              'OperatorsAndRelations', 'Arrows', 'LabeledArrows',
              'LogicSetsSymbols', 'Greek']
DEFAULT_CASES = (['empty', 'sidebar-hover', 'palette-hover'] +
                 ['category:' + name for name in CATEGORIES] +
                 ['formula', 'canvas-input', 'focus-loss', 'minimized'])



def same_geometry(before, after):
    return all(abs(before[name] - after[name]) < .1 for name in ('x', 'y', 'width', 'height'))


class Session:
    """Own an isolated editor and its fixture state, preserving the display session."""

    def __init__(self, binary, renderer, output, diagnostics=True):
        self.temporary = tempfile.TemporaryDirectory(prefix='eqntide-idle-')
        self.root = Path(self.temporary.name)
        self.output = output
        self.binary = binary
        self.settings = self.root / 'config/eqntide/settings.json'
        self.settings.parent.mkdir(parents=True)
        self.settings.write_text(json.dumps(dict(sidebar_collapsed=True, zoom=2.4,
                                                theme='dark', category='Fractions', font_pt=13)))
        self.original_path = Path(os.environ.get('XDG_CONFIG_HOME', str(Path.home() / '.config'))) / 'eqntide/settings.json'
        self.original = fingerprint(self.original_path)
        environment = os.environ.copy()
        environment.update(XDG_CONFIG_HOME=str(self.root / 'config'),
                           XDG_DATA_HOME=str(self.root / 'data'))
        environment.pop('EQNTIDE_IDLE_REPORT', None)
        self.environment = environment
        if diagnostics:
            environment['EQNTIDE_IDLE_REPORT'] = str(output / 'diagnostics.json')
        self.ime_status = (subprocess.check_output(['fcitx5-remote'], text=True).strip()
                           if shutil.which('fcitx5-remote') else None)
        self.log = open(output / 'process.log', 'w')
        self.process = subprocess.Popen([str(binary), '--' + renderer], env=environment,
                                        stdout=self.log, stderr=self.log, start_new_session=True)
        self.started = time.monotonic()

    def ready(self, device):
        for attempt in range(40):
            if self.process.poll() is not None:
                raise RuntimeError('Editor exited before benchmark: see process.log')
            info = kwin('list', self.process.pid)
            if info['windows']:
                time.sleep(2)
                kwin('activate', self.process.pid)
                time.sleep(.3)
                window = kwin('list', self.process.pid)['windows'][0]
                device.click(round(window['client']['x'] + 200), round(window['client']['y'] + 200))
                time.sleep(.3)
                self.screenshot('startup-before')
                if not all(abs(window['geometry'][name] - expected) <= 2 for name, expected in window['area'].items()):
                    device.chord(125, 104)
                    time.sleep(.5)
                    self.screenshot('startup-after')
                for geometry_attempt in range(60):
                    candidate = kwin('list', self.process.pid)['windows'][0]
                    if all(abs(candidate['geometry'][name] - expected) <= 2 for name, expected in candidate['area'].items()):
                        time.sleep(.2)
                        if same_geometry(kwin('list', self.process.pid)['windows'][0]['client'], candidate['client']):
                            break
                    time.sleep(.2)
                else:
                    raise RuntimeError(f'The editor did not acknowledge native maximization: {candidate}')
                # Return to the fresh profile's normal size so wide palettes overflow.
                device.chord(125, 104)
                for geometry_attempt in range(40):
                    candidate = kwin('list', self.process.pid)['windows'][0]
                    restored = (candidate['client']['width'] >= 1056
                                and candidate['client']['height'] >= 568
                                and candidate['geometry']['width'] < candidate['area']['width'] - 2)
                    if restored:
                        time.sleep(.2)
                        if same_geometry(kwin('list', self.process.pid)['windows'][0]['client'], candidate['client']):
                            break
                    time.sleep(.2)
                else:
                    raise RuntimeError(f'Native unmaximize did not reach stable normal geometry: {candidate}')
                kwin('activate', self.process.pid)
                time.sleep(.3)
                self.window = kwin('list', self.process.pid)['windows'][0]
                break
            time.sleep(.25)
        else:
            raise RuntimeError('Benchmark window was not created')
        executable = Path('/proc') / str(self.process.pid) / 'exe'
        if not executable.exists():
            raise RuntimeError('Launch was forwarded to another instance')
        opened = [os.readlink(entry) for entry in (Path('/proc') / str(self.process.pid) / 'fd').iterdir()
                  if entry.exists()]
        if str(self.root / 'data/eqntide/desktop.lock') not in opened:
            raise RuntimeError('Desktop lock is not inside the isolated state root')
        self.client = self.window['client']
        return self.window

    def point(self, x, y):
        return round(self.client['x'] + x), round(self.client['y'] + y)

    def activate(self):
        kwin('activate', self.process.pid)
        time.sleep(.15)
        window = kwin('list', self.process.pid)['windows'][0]
        if not window['active'] or window['minimized']:
            raise RuntimeError('Benchmark editor did not receive focus')
        if not same_geometry(window['client'], self.client):
            raise RuntimeError(f'Benchmark geometry changed: {self.client} -> {window["client"]}')

    def screenshot(self, name):
        subprocess.run(['spectacle', '-b', '-n', '-a', '-o', str(self.output / (name + '.png'))],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)

    def checkpoint(self):
        report = self.output / 'diagnostics.json'
        if 'EQNTIDE_IDLE_REPORT' not in self.environment:
            return
        before = fingerprint(report)
        environment = self.environment.copy()
        environment.pop('EQNTIDE_IDLE_REPORT', None)
        subprocess.run([str(self.binary), '--idle-report'], env=environment, check=True,
                       stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, timeout=10)
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if fingerprint(report) != before:
                return
            time.sleep(.02)
        raise RuntimeError('Diagnostic checkpoint was not delivered')

    def close(self, device=None):
        try:
            if self.process.poll() is None and device is not None:
                kwin('activate', self.process.pid)
                time.sleep(.2)
                self.client = kwin('list', self.process.pid)['windows'][0]['client']
                device.click(*self.point(140, self.client['height'] - 130))
                device.chord(29, 30)
                device.chord(14)
                time.sleep(.5)
                device.chord(56, 62)
                try:
                    self.process.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    self.process.terminate()
            if self.process.poll() is None:
                self.process.terminate()
            self.process.wait(timeout=8)
        finally:
            self.log.close()
            if self.ime_status is not None:
                subprocess.run(['fcitx5-remote', '-o' if self.ime_status == '2' else '-c'], check=True)
            gpu_log = self.root / 'data/eqntide/logs/desktop_gpu.log'
            if gpu_log.exists():
                (self.output / 'adapter.txt').write_text(gpu_log.read_text())
            if fingerprint(self.original_path) != self.original:
                raise RuntimeError('Original user preferences changed during benchmark')
            self.temporary.cleanup()


def select_case(session, device, case):
    session.activate()
    category = None
    if case == 'empty':
        device.click(*session.point(140, session.client['height'] - 130))
        device.chord(29, 30)
        device.chord(14)
        device.click(*session.point(200, 200))
        device.click(*session.point(34, 25))
    if case.startswith('category:'):
        category = case.split(':', 1)[1]
        device.click(*session.point(34, 25 + 40 * CATEGORIES.index(category)))
        time.sleep(.3)
        if json.loads(session.settings.read_text())['category'] != category:
            raise RuntimeError('Category click did not select ' + category)
    elif case == 'formula':
        device.click(*session.point(34, 25 + 40 * CATEGORIES.index('Greek')))
        device.click(*session.point(140, session.client['height'] - 130))
        device.chord(29, 30)
        device.text('\\frac{x+1}{2}')
        time.sleep(.4)
    elif case == 'restore':
        device.click(*session.point(200, 200))
        kwin('minimize', session.process.pid)
        time.sleep(.3)
        environment = session.environment.copy()
        environment.pop('EQNTIDE_IDLE_REPORT', None)
        subprocess.run([str(session.binary)], env=environment, check=True,
                       stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, timeout=10)
        # winit's Wayland focus/unminimize calls are unsupported. Verify hidden
        # IPC delivery, then restore through the compositor as a user would.
        session.checkpoint()
        session.activate()
    elif case.startswith('wheel:'):
        mode = case.split(':')[1]
        if mode not in ('fit', 'left', 'right', 'moving'):
            raise ValueError('Unknown wheel mode: ' + mode)
        category = 'Fractions' if mode == 'fit' else 'LogicSetsSymbols'
        device.click(*session.point(34, 25 + 40 * CATEGORIES.index(category)))
        device.move(*session.point(400, 60))
        device.scroll(-100 if mode == 'right' else 100)
        if mode == 'moving':
            device.scroll(-3)
        time.sleep(.5)
    elif case == 'scroll':
        device.click(*session.point(34, 25 + 40 * CATEGORIES.index('LogicSetsSymbols')))
        device.move(*session.point(400, 60))
        time.sleep(.3)
        session.screenshot('scroll-before')
        device.scroll(-4)
        time.sleep(.3)
        session.screenshot('scroll-after')
    elif case in ('ime-word', 'ime-preedit', 'ime-commit'):
        device.click(*session.point(140, session.client['height'] - 130))
        device.chord(29, 30)
        device.chord(14)
        subprocess.run(['fcitx5-remote', '-o'], check=True)
        device.text('tie6ng1' + (' ' if case == 'ime-commit' else ''))
    elif case == 'canvas-input':
        select_case(session, device, 'formula')
        device.click(*session.point(200, 200))
        device.text('y')
        device.chord(29, 44)
        device.chord(29, 21)
    if case in ('focus-loss', 'minimized'):
        select_case(session, device, 'canvas-input')
    if case == 'sidebar-hover':
        device.move(*session.point(34, 25))
    elif case == 'palette-hover':
        device.move(*session.point(105, 26))
    else:
        device.move(15, 15)
    if case == 'focus-loss':
        # Showing the desktop transfers focus without interacting with user windows.
        device.chord(125, 32)
        time.sleep(.3)
    elif case == 'minimized':
        kwin('minimize', session.process.pid)
        time.sleep(.3)
    return category


def measure(session, seconds, case, expected_category, device=None, wheel_hz=10):
    before = snapshot(session.process.pid)
    preferences = fingerprint(session.settings)
    pointer = kwin('pointer')['pointer']
    rows = []
    invalid = []
    deadline = time.monotonic() + seconds
    wheel_times = []
    next_wheel = time.monotonic()
    next_sample = next_wheel + 1
    while time.monotonic() < deadline:
        now = time.monotonic()
        if case.startswith('wheel:') and now >= next_wheel:
            mode = case.split(':')[1]
            direction = 1 if mode == 'left' else -1
            if mode == 'moving':
                direction = 1 if len(wheel_times) % 4 < 2 else -1
            device.event(1, 2, 8, direction)
            wheel_times.append(now)
            next_wheel += 1 / wheel_hz
        if now < next_sample:
            time.sleep(min(.01, max(0, deadline - now)))
            continue
        next_sample += 1
        after = snapshot(session.process.pid)
        row = difference(before, after)
        row['elapsed'] = after.elapsed
        rows.append(row)
        before = after
        info = kwin('list', session.process.pid)
        if not info['windows']:
            raise RuntimeError('Benchmark window disappeared')
        window = info['windows'][0]
        if max(abs(info['pointer'][axis] - pointer[axis]) for axis in ('x', 'y')) > 2:
            invalid.append(f'Unexpected pointer movement: {pointer} -> {info["pointer"]}')
        if not same_geometry(window['client'], session.client):
            invalid.append(f'Unexpected window geometry: {session.client} -> {window["client"]}')
        if case not in ('focus-loss', 'minimized') and not window['active']:
            invalid.append('Unexpected focus loss')
        if case == 'minimized' and not window['minimized']:
            invalid.append('Unexpected restore')
        if case == 'focus-loss' and window['active']:
            invalid.append('Unexpected focus gain')
        if fingerprint(session.settings) != preferences:
            invalid.append('Preferences changed during idle')
        if expected_category and json.loads(session.settings.read_text())['category'] != expected_category:
            invalid.append('Unexpected category')
    if wheel_times and any(abs((later - earlier) - 1 / wheel_hz) > .05
                           for earlier, later in zip(wheel_times, wheel_times[1:])):
        invalid.append('Wheel cadence missed by more than 50 ms')
    after = snapshot(session.process.pid)
    if after.elapsed > before.elapsed:
        rows.append(difference(before, after))
    return rows, sorted(set(invalid)), {'before': preferences, 'after': fingerprint(session.settings),
                                      'wheel_times': wheel_times}


def run(arguments):
    with exclusive_input():
        return run_exclusive(arguments)


def run_exclusive(arguments):
    output = arguments.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    binary = arguments.binary.resolve()
    harness_hashes = {}
    (output / 'harness').mkdir()
    for name in ('desktop_idle.py', 'native_input.py', 'idle_metrics.py'):
        content = Path(__file__).with_name(name).read_bytes()
        harness_hashes[name] = hashlib.sha256(content).hexdigest()
        (output / 'harness' / name).write_bytes(content)
    cases = arguments.cases.split(',') if arguments.cases else DEFAULT_CASES
    result = {'binary': str(binary), 'sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
              'harness_sha256': harness_hashes,
              'wall_to_monotonic': time.time() - time.monotonic(),
              'revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
              'renderer': arguments.renderer, 'protocol': os.environ.get('XDG_SESSION_TYPE'),
              'cpu_normalization': '100 percent = one logical CPU', 'logical_cpus': os.cpu_count(),
              'build_options': 'release; LTO=off; codegen-units=16',
              'settle_seconds': arguments.settle, 'measure_seconds': arguments.seconds,
              'repetitions': arguments.repetitions, 'runs': []}
    session = Session(binary, arguments.renderer, output, not arguments.no_diagnostics)
    try:
        with NativeInput() as device:
            try:
                result['window'] = session.ready(device)
                result['state_root'] = str(session.root)
                result['pid'] = session.process.pid
                result['fixture_preferences'] = json.loads(session.settings.read_text())
                result['original_preferences_before'] = session.original
                result['executable'] = os.readlink(f'/proc/{session.process.pid}/exe')
                for repetition in range(arguments.repetitions):
                    for index, case in enumerate(cases):
                        category = select_case(session, device, case)
                        time.sleep(arguments.settle)
                        if case not in ('focus-loss', 'minimized'):
                            session.screenshot(f'{repetition}-{index}-{case.replace(":", "-")}')
                            time.sleep(.2)
                            if case.startswith('wheel:'):
                                device.move(*session.point(401, 60))
                                device.move(*session.point(400, 60))
                                time.sleep(.2)
                        started = time.monotonic()
                        rows, invalid, preferences = measure(session, arguments.seconds, case, category, device, arguments.wheel_hz)
                        run_result = {'case': case, 'repetition': repetition, 'start': started,
                                      'end': time.monotonic(), 'samples': rows, 'invalid': invalid,
                                      'preferences': preferences, 'wheel_hz': arguments.wheel_hz,
                                      'cpu_core_mean': statistics.mean(row['cpu_core_percent'] for row in rows),
                                      'disk_write_bytes': sum(row['disk_write_bytes'] for row in rows)}
                        result['runs'].append(run_result)
                        if case.startswith('wheel:'):
                            recovery_start = time.monotonic()
                            recovery_rows, recovery_invalid, recovery_preferences = measure(
                                session, 5, 'wheel-recovery', category)
                            result['runs'].append(dict(
                                case='recovery:' + case, repetition=repetition,
                                start=recovery_start, end=time.monotonic(),
                                samples=recovery_rows, invalid=recovery_invalid,
                                preferences=recovery_preferences,
                                cpu_core_mean=statistics.mean(row['cpu_core_percent'] for row in recovery_rows),
                                disk_write_bytes=sum(row['disk_write_bytes'] for row in recovery_rows)))
                        if case == 'focus-loss':
                            device.chord(125, 32)
                            time.sleep(.3)
                        elif case == 'minimized':
                            session.activate()
                        session.checkpoint()
                        print(json.dumps({name: run_result[name] for name in
                                          ['case', 'repetition', 'cpu_core_mean', 'disk_write_bytes', 'invalid']}), flush=True)
                        # Persist harness results after the measured interval, never inside it.
                        export_json(output / 'resources.json', result)
            finally:
                session.close(device if hasattr(session, "client") else None)
    finally:
        if session.process.poll() is None:
            session.close()
        result['original_preferences_after'] = fingerprint(session.original_path)
        export_json(output / 'resources.json', result)
    diagnostics_path = output / 'diagnostics.json'
    if diagnostics_path.exists():
        annotate_diagnostics(result, json.loads(diagnostics_path.read_text()))
        export_json(output / 'resources.json', result)
    return 1 if any(run_result['invalid'] for run_result in result['runs']) else 0


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--renderer', choices=['wgpu', 'software', 'glow'], default='wgpu')
    parser.add_argument('--seconds', type=float, default=30)
    parser.add_argument('--settle', type=float, default=5)
    parser.add_argument('--repetitions', type=int, default=3)
    parser.add_argument('--cases', default='')
    parser.add_argument('--wheel-hz', type=float, choices=[10, 20], default=10)
    parser.add_argument('--no-diagnostics', action='store_true')
    def stop_benchmark(signum, frame):
        raise KeyboardInterrupt('Benchmark interrupted')

    signal.signal(signal.SIGTERM, stop_benchmark)
    raise SystemExit(run(parser.parse_args()))
