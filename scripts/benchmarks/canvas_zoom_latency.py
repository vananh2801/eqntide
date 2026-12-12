"""Measure native mouse/keyboard zoom and high-zoom typing latency on eqntide-desktop."""

import argparse
import json
from pathlib import Path
import statistics
import time

from desktop_idle import Session
from idle_metrics import difference, export_json, snapshot
from native_input import NativeInput, exclusive_input


EQUATION_LARGE = (
    r"\int_0^\infty \frac{x^2}{\sqrt{x+1}} dx + "
    r"\sum_{i=1}^n \frac{a_i}{b_i + \sqrt{c_i}}"
)


def read_proc_rss_hwm_kb(pid):
    status = (Path('/proc') / str(pid) / 'status').read_text()
    rss_kb = 0
    hwm_kb = 0
    for line in status.splitlines():
        if line.startswith('VmRSS:'):
            rss_kb = int(line.split()[1])
        elif line.startswith('VmHWM:'):
            hwm_kb = int(line.split()[1])
    return rss_kb, hwm_kb


def collect_traces(diagnostics):
    traces = []
    for second in sorted((int(key) for key in diagnostics['buckets'])):
        bucket = diagnostics['buckets'][str(second)]
        traces.extend(bucket.get('traces', []))
    traces.sort(key=lambda item: item['elapsed_us'])
    return traces


def summarize_ms(values_ms):
    if not values_ms:
        return dict(count=0, median_ms=None, p95_ms=None, max_ms=None)
    ordered = sorted(values_ms)
    p95_index = min(len(ordered) - 1, max(0, int(round(0.95 * (len(ordered) - 1)))))
    return dict(
        count=len(ordered),
        median_ms=round(statistics.median(ordered), 3),
        p95_ms=round(ordered[p95_index], 3),
        max_ms=round(ordered[-1], 3),
    )


def analyze_window(traces, start_us, end_us, target_zoom=None):
    window_traces = [item for item in traces if start_us <= item['elapsed_us'] <= end_us]
    wheel_to_present_ms = []
    wheel_to_settle_ms = []
    key_to_render_ms = []
    key_to_present_ms = []
    render_durations_ms = []
    paint_durations_ms = []
    upload_bytes = 0

    for idx, item in enumerate(window_traces):
        if item['kind'] == 'equation-render':
            render_durations_ms.append(item['duration_us'] / 1000.0)
        elif item['kind'] == 'paint-present':
            paint_durations_ms.append(item['duration_us'] / 1000.0)
            upload_bytes += int(item['detail'].get('upload_bytes', 0))
        elif item['kind'] == 'input-wheel':
            next_present = next(
                (cand for cand in window_traces[idx + 1:] if cand['kind'] == 'paint-present'),
                None,
            )
            if next_present is not None:
                wheel_to_present_ms.append((next_present['elapsed_us'] - item['elapsed_us']) / 1000.0)
            if target_zoom is not None:
                next_render = next(
                    (
                        cand
                        for cand in window_traces[idx + 1:]
                        if cand['kind'] == 'equation-render'
                        and abs(float(cand['detail'].get('zoom', 0.0)) - target_zoom) < 0.05
                    ),
                    None,
                )
                if next_render is not None:
                    wheel_to_settle_ms.append((next_render['elapsed_us'] - item['elapsed_us']) / 1000.0)
        elif item['kind'] == 'input-keyboard':
            next_render = next(
                (cand for cand in window_traces[idx + 1:] if cand['kind'] == 'equation-render'),
                None,
            )
            if next_render is not None:
                key_to_render_ms.append((next_render['elapsed_us'] - item['elapsed_us']) / 1000.0)
                next_present = next(
                    (
                        cand
                        for cand in window_traces[idx + 1:]
                        if cand['kind'] == 'paint-present' and cand['elapsed_us'] >= next_render['elapsed_us']
                    ),
                    None,
                )
                if next_present is not None:
                    key_to_present_ms.append((next_present['elapsed_us'] - item['elapsed_us']) / 1000.0)

    return dict(
        wheel_to_present=summarize_ms(wheel_to_present_ms),
        wheel_to_settle=summarize_ms(wheel_to_settle_ms),
        key_to_render=summarize_ms(key_to_render_ms),
        key_to_present=summarize_ms(key_to_present_ms),
        equation_render=summarize_ms(render_durations_ms),
        paint_present=summarize_ms(paint_durations_ms),
        upload_bytes=upload_bytes,
    )


def mark_time_us(session):
    session.checkpoint()
    report = json.loads((session.output / 'diagnostics.json').read_text())
    traces = collect_traces(report)
    if traces:
        return traces[-1]['elapsed_us']
    return 0


def set_latex_equation(session, device, text):
    # Focus LaTeX box, select all, and type formula.
    device.click(*session.point(160, session.client['height'] - 130))
    device.chord(29, 30)  # Ctrl+A
    device.text(text)
    time.sleep(0.6)


def zoom_canvas_steps(session, device, steps):
    canvas_pt = session.point(400, 240)
    device.move(*canvas_pt)
    device.key(29, True)  # Left Ctrl down
    time.sleep(0.05)
    for step in steps:
        device.event(1, 2, 8, step)
        time.sleep(0.02)
    device.key(29, False)
    time.sleep(0.35)


def run(arguments):
    output = arguments.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    with exclusive_input():
        session = Session(arguments.binary.resolve(), arguments.renderer, output)
        try:
            with NativeInput() as device:
                session.ready(device)
                # Load a medium-complex equation in the LaTeX box.
                set_latex_equation(session, device, EQUATION_LARGE)

                # Reset zoom to 1.5x via canvas Ctrl+Wheel down.
                device.click(*session.point(400, 240))
                zoom_canvas_steps(session, device, [-1] * 12)

                # Phase 1: Rapid Ctrl+Wheel burst zoom from 1.5x up to 4.0x (13 notches @ ~20ms).
                burst_start_us = mark_time_us(session)
                before_burst = snapshot(session.process.pid)
                zoom_canvas_steps(session, device, [1] * 13)
                after_burst = snapshot(session.process.pid)
                burst_end_us = mark_time_us(session)
                burst_rss_kb, burst_hwm_kb = read_proc_rss_hwm_kb(session.process.pid)

                # Phase 2: Typing on the canvas at 4.0x zoom.
                device.click(*session.point(400, 240))
                type_4x_start_us = mark_time_us(session)
                before_type_4x = snapshot(session.process.pid)
                device.text('a+b+c+d+e+f')
                time.sleep(0.35)
                after_type_4x = snapshot(session.process.pid)
                type_4x_end_us = mark_time_us(session)

                # Phase 3: Zoom back down to 1.5x and type on canvas.
                zoom_down_start_us = mark_time_us(session)
                zoom_canvas_steps(session, device, [-1] * 13)
                zoom_down_end_us = mark_time_us(session)

                device.click(*session.point(400, 240))
                type_15x_start_us = mark_time_us(session)
                before_type_15x = snapshot(session.process.pid)
                device.text('g+h+i+j+k+l')
                time.sleep(0.35)
                after_type_15x = snapshot(session.process.pid)
                type_15x_end_us = mark_time_us(session)

                # Phase 4: Footer zoom control wheel adjustment.
                session.checkpoint()
                diag_state = json.loads((session.output / 'diagnostics.json').read_text())
                footer_rect = None
                for bucket in diag_state['buckets'].values():
                    state = bucket.get('state')
                    if state and state.get('footer_zoom_rect'):
                        footer_rect = state['footer_zoom_rect']
                assert footer_rect is not None, 'missing footer_zoom_rect in diagnostics'
                footer_zoom_pt = session.point(
                    (footer_rect[0] + footer_rect[2]) / 2.0,
                    (footer_rect[1] + footer_rect[3]) / 2.0,
                )
                device.move(*footer_zoom_pt)
                footer_start_us = mark_time_us(session)
                for _ in range(5):
                    device.event(1, 2, 8, 1)
                    time.sleep(0.03)
                time.sleep(0.35)
                footer_end_us = mark_time_us(session)

                # Phase 5: Idle recovery window after zoom settles (1.5 seconds).
                before_idle = snapshot(session.process.pid)
                idle_start_us = mark_time_us(session)
                time.sleep(1.5)
                idle_end_us = mark_time_us(session)
                after_idle = snapshot(session.process.pid)

                session.checkpoint()
                diagnostics = json.loads((session.output / 'diagnostics.json').read_text())
                traces = collect_traces(diagnostics)

                idle_counts = {}
                for bucket in diagnostics['buckets'].values():
                    for key, value in bucket.get('counts', {}).items():
                        if key in ('ui-pass', 'paint-present', 'deadline-wakeup'):
                            idle_counts[key] = idle_counts.get(key, 0) + value

                # Count ui-pass/paint-present strictly inside the settled idle trace window.
                idle_paint_traces = [
                    item for item in traces
                    if idle_start_us < item['elapsed_us'] < idle_end_us and item['kind'] == 'paint-present'
                ]

                final_rss_kb, final_hwm_kb = read_proc_rss_hwm_kb(session.process.pid)
                latest_state = None
                for second in sorted((int(key) for key in diagnostics['buckets'])):
                    candidate_state = diagnostics['buckets'][str(second)].get('state')
                    if candidate_state is not None:
                        latest_state = candidate_state
                summary = {
                    'renderer': arguments.renderer,
                    'zoom_burst_to_4x': {
                        **analyze_window(traces, burst_start_us, burst_end_us, target_zoom=4.0),
                        'proc': difference(before_burst, after_burst),
                        'vm_rss_kb': burst_rss_kb,
                        'vm_hwm_kb': burst_hwm_kb,
                    },
                    'zoom_down_to_1_5x': analyze_window(traces, zoom_down_start_us, zoom_down_end_us, target_zoom=1.5),
                    'typing_at_4x': {
                        **analyze_window(traces, type_4x_start_us, type_4x_end_us),
                        'proc': difference(before_type_4x, after_type_4x),
                    },
                    'typing_at_1_5x': {
                        **analyze_window(traces, type_15x_start_us, type_15x_end_us),
                        'proc': difference(before_type_15x, after_type_15x),
                    },
                    'footer_zoom_wheel': analyze_window(traces, footer_start_us, footer_end_us),
                    'idle_recovery': {
                        'proc': difference(before_idle, after_idle),
                        'idle_paint_presents': len(idle_paint_traces),
                        'total_counts': idle_counts,
                    },
                    'latest_state': latest_state,
                    'final_vm_rss_kb': final_rss_kb,
                    'final_vm_hwm_kb': final_hwm_kb,
                }
                export_json(output / 'latency-summary.json', summary)
                print(json.dumps(summary, indent=2))
        finally:
            session.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--renderer', choices=('wgpu', 'software'), required=True)
    parser.add_argument('--output', type=Path, required=True)
    run(parser.parse_args())


if __name__ == '__main__':
    main()
