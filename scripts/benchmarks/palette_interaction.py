"""Exercise palette boundaries and editor input with real KDE Wayland mouse/keyboard events."""

import argparse
import json
from pathlib import Path
import time

from desktop_idle import CATEGORIES, Session
from idle_metrics import export_json, snapshot, difference
from native_input import NativeInput, exclusive_input


def observe(session):
    session.checkpoint()
    report = json.loads((session.output / 'diagnostics.json').read_text())
    states = [bucket['state'] for bucket in report['buckets'].values()
              if bucket['state'] is not None]
    return states[-1]


def select(session, device, category):
    device.click(*session.point(34, 25 + 40 * CATEGORIES.index(category)))
    time.sleep(.3)
    state = observe(session)
    assert state['category'] == category, state
    return state['palette']


def park(session, device, palette, location):
    left, top, right, bottom = palette['rect']
    if location == 'empty':
        position = ((left + right) / 2, top + 34)
    elif location == 'strip':
        position = (left + 6 if palette['offset'] > 0 else right - 6, top + 16)
    else:
        position = (left + 24, top + 16)
    device.move(*session.point(*position))
    return position


def burst(device, direction, hz=20, count=20):
    started = time.monotonic()
    for index in range(count):
        time.sleep(max(0, started + index / hz - time.monotonic()))
        device.event(1, 2, 8, direction)


def run(arguments):
    output = arguments.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    results = []
    with exclusive_input():
        session = Session(arguments.binary.resolve(), arguments.renderer, output)
        try:
            with NativeInput() as device:
                try:
                    session.ready(device)
                    for category in ('Fractions', 'LogicSetsSymbols'):
                        palette = select(session, device, category)
                        assert (palette['max_offset'] == 0) == (category == 'Fractions')
                        for right_edge in (False, True):
                            for location in ('tile', 'empty', 'strip'):
                                if location == 'strip' and category == 'Fractions':
                                    continue
                                park(session, device, palette, 'tile')
                                device.scroll(-100 if right_edge else 100)
                                time.sleep(.5)
                                palette = observe(session)['palette']
                                target = palette['max_offset'] if right_edge else 0
                                assert abs(palette['offset'] - target) < .1
                                park(session, device, palette, location)
                                # Include tooltip-visible and pre-tooltip streams at both rates.
                                time.sleep(.7 if location == 'tile' else .1)
                                burst(device, -1 if right_edge else 1)
                                state = observe(session)
                                assert abs(state['palette']['offset'] - target) < .1
                                if palette['max_offset'] > 0:
                                    device.scroll(1 if right_edge else -1)
                                    time.sleep(.2)
                                    reversed_palette = observe(session)['palette']
                                    assert abs(reversed_palette['offset'] - target) > 1, reversed_palette
                                    palette = reversed_palette
                                before = snapshot(session.process.pid)
                                time.sleep(1)
                                recovery = difference(before, snapshot(session.process.pid))
                                results.append(dict(category=category, right_edge=right_edge,
                                                    location=location, recovery=recovery))
                                export_json(output / 'interactions.json', results)
                    # Reach an edge from inside the range, then reverse on the next notch.
                    palette = select(session, device, 'LogicSetsSymbols')
                    park(session, device, palette, 'tile')
                    device.scroll(-100)
                    time.sleep(.5)
                    palette = observe(session)['palette']
                    assert abs(palette['offset'] - palette['max_offset']) < .1
                    device.scroll(1)
                    time.sleep(.2)
                    assert observe(session)['palette']['offset'] < palette['max_offset']
                    # Drag from a tile without inserting, then verify the overlay intercepts clicks.
                    state = observe(session)
                    palette = state['palette']
                    source = state['source']
                    position = park(session, device, palette, 'tile')
                    device.key(272, True)
                    device.move(*session.point(position[0] + 50, position[1]))
                    device.key(272, False)
                    time.sleep(.3)
                    state = observe(session)
                    assert state['source'] == source
                    assert state['palette']['offset'] < palette['offset']
                    palette = state['palette']
                    if palette['offset'] > 0:
                        position = park(session, device, palette, 'strip')
                        device.click(*session.point(*position))
                        time.sleep(.3)
                        assert observe(session)['source'] == source
                    # A normal tile click and keyboard edit remain responsive after blocked input.
                    palette = select(session, device, 'Fractions')
                    position = park(session, device, palette, 'tile')
                    device.click(*session.point(*position))
                    time.sleep(.5)
                    assert observe(session)['source'] != source
                    device.click(*session.point(140, session.client['height'] - 130))
                    device.chord(29, 30)
                    device.text('x+1')
                    time.sleep(.5)
                    assert observe(session)['source'] == 'x+1'
                    # Wait for the draft to commit before exercising the enabled canvas.
                    deadline = time.monotonic() + 3
                    while True:
                        state = observe(session)
                        if not state['draft_dirty'] and not state['render_busy']:
                            break
                        if time.monotonic() >= deadline:
                            raise RuntimeError('The edited draft did not finish rendering')
                        time.sleep(.1)
                    # Wheel ownership returns to the canvas and its zoom control.
                    device.click(*session.point(400, 280))
                    before_zoom = json.loads(session.settings.read_text())['zoom']
                    device.move(*session.point(400, 280))
                    device.key(29, True)
                    time.sleep(.08)
                    device.scroll(1)
                    device.key(29, False)
                    time.sleep(.4)
                    after_zoom = json.loads(session.settings.read_text())['zoom']
                    assert after_zoom != before_zoom
                    session.screenshot('after-keyboard')
                    results.append(dict(editor_typing='x+1', drag_and_click=True))
                    export_json(output / 'interactions.json', results)
                finally:
                    session.close(device if hasattr(session, 'client') else None)
        finally:
            if session.process.poll() is None:
                session.close()
    print(json.dumps(dict(passed=True, cases=len(results))))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--renderer', choices=['wgpu', 'software', 'glow'], default='wgpu')
    run(parser.parse_args())
