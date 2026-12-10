"""Development-only KDE Wayland window inspection and Linux uinput automation."""

import sys

if sys.platform == "linux":
    import fcntl
else:
    fcntl = None
import json
import contextlib
import os
from pathlib import Path
import struct
import tempfile
import time


@contextlib.contextmanager
def exclusive_input():
    if fcntl is None:
        raise RuntimeError('Native benchmark requires Linux')
    directory = Path(os.environ.get('XDG_RUNTIME_DIR', tempfile.gettempdir()))
    with open(directory / f'eqntide-idle-input-{os.getuid()}.lock', 'w') as lock:
        try:
            fcntl.flock(lock.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as error:
            raise RuntimeError('Another native benchmark already owns mouse and keyboard') from error
        yield


class NativeInput:
    """Emit real Linux keyboard and relative pointer events; release on exit."""

    def __init__(self):
        if fcntl is None:
            raise RuntimeError("Native input requires Linux uinput")
        self.devices = []
        self.held = set()
        for pointer in (False, True):
            descriptor = os.open('/dev/uinput', os.O_WRONLY | os.O_NONBLOCK)
            self.devices.append(descriptor)
            fcntl.ioctl(descriptor, 0x40045564, 1)
            codes = (272, 273, 274) if pointer else range(1, 249)
            for code in codes:
                fcntl.ioctl(descriptor, 0x40045565, code)
            if pointer:
                fcntl.ioctl(descriptor, 0x40045564, 2)
                for axis in (0, 1, 8):
                    fcntl.ioctl(descriptor, 0x40045566, axis)
            name = ('EqnTide benchmark pointer' if pointer else 'EqnTide benchmark keyboard').encode()
            fcntl.ioctl(descriptor, 0x405C5503, struct.pack('HHHH80sI', 3, 0x1234, 0x5678, 1, name, 0))
            fcntl.ioctl(descriptor, 0x5501)
        time.sleep(1)

    def event(self, device, kind, code, value):
        os.write(self.devices[device], struct.pack('llHHi', 0, 0, kind, code, value))
        os.write(self.devices[device], struct.pack('llHHi', 0, 0, 0, 0, 0))

    def key(self, code, pressed):
        device = int(code >= 272)
        self.event(device, 1, code, int(pressed))
        if pressed:
            self.held.add(code)
        else:
            self.held.discard(code)

    def chord(self, *codes):
        try:
            for code in codes:
                self.key(code, True)
            time.sleep(.04)
        finally:
            for code in reversed(codes):
                self.key(code, False)
        time.sleep(.08)

    def move(self, x, y):
        for attempt in range(12):
            position = kwin('pointer')['pointer']
            delta_x, delta_y = x - position['x'], y - position['y']
            if abs(delta_x) <= 1 and abs(delta_y) <= 1:
                return
            self.event(1, 2, 0, round(delta_x / 2) or (1 if delta_x > 0 else -1) if delta_x else 0)
            self.event(1, 2, 1, round(delta_y / 2) or (1 if delta_y > 0 else -1) if delta_y else 0)
            time.sleep(.1)
        raise RuntimeError(f'Pointer did not reach {(x, y)}: {kwin()["pointer"]}')

    def scroll(self, steps):
        self.event(1, 2, 8, int(steps))
        time.sleep(.15)

    def click(self, x, y):
        self.move(x, y)
        self.chord(272)

    def text(self, value):
        codes = dict(zip('1234567890', range(2, 12)))
        for letters, first in [('qwertyuiop', 16), ('asdfghjkl', 30), ('zxcvbnm', 44)]:
            codes.update(zip(letters, range(first, first + len(letters))))
        codes.update({' ': 57, '\\': 43, '{': 26, '}': 27, '+': 13, '=': 13, '^': 7, '_': 12, '/': 53})
        for char in value:
            code = codes[char.lower()]
            if char in '{}+^_' or char.isupper():
                self.chord(42, code)
            else:
                self.chord(code)

    def close(self):
        for code in tuple(self.held):
            self.key(code, False)
        for descriptor in self.devices:
            fcntl.ioctl(descriptor, 0x5502)
            os.close(descriptor)
        self.devices.clear()

    def __enter__(self):
        return self

    def __exit__(self, *details):
        self.close()


def kwin(action='list', pid=0):
    """Inspect or operate only the selected PID through a short-lived KWin script."""
    import dbus
    import dbus.service
    from dbus.mainloop.glib import DBusGMainLoop
    from gi.repository import GLib

    DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    service_name = 'org.eqntide.Benchmark.P' + str(os.getpid()) + '.R' + str(time.monotonic_ns())
    name = dbus.service.BusName(service_name, bus)
    result = []

    class Receiver(dbus.service.Object):
        @dbus.service.method('org.eqntide.Benchmark', in_signature='s')
        def record(self, payload):
            result.append(json.loads(payload))

    receiver = Receiver(bus, '/Benchmark')
    source = '''
const windows = workspace.windowList().filter(window => window.pid === PID);
for (const window of windows) {
    if (ACTION === "activate") { window.minimized = false; workspace.activeWindow = window; }
    if (ACTION === "minimize") window.minimized = true;
}
const info = workspace.windowList().filter(window => ACTION !== "pointer" && (PID === 0 || window.pid === PID)).map(window => ({
    movable:window.moveable,resizable:window.resizeable,pid: window.pid, caption: window.caption, active: window.active, minimized: window.minimized,
    id: window.internalId.toString(), geometry: {x:window.frameGeometry.x,y:window.frameGeometry.y,width:window.frameGeometry.width,height:window.frameGeometry.height},
    client: {x:window.clientGeometry.x,y:window.clientGeometry.y,width:window.clientGeometry.width,height:window.clientGeometry.height},
    area: {x:workspace.clientArea(KWin.MaximizeArea, window).x,y:workspace.clientArea(KWin.MaximizeArea, window).y,width:workspace.clientArea(KWin.MaximizeArea, window).width,height:workspace.clientArea(KWin.MaximizeArea, window).height}
}));
callDBus("org.eqntide.Benchmark", "/Benchmark", "org.eqntide.Benchmark", "record", JSON.stringify({action:ACTION,matched:windows.length,windows:info,pointer:{x:workspace.cursorPos.x,y:workspace.cursorPos.y}}));
'''.replace('PID', str(int(pid))).replace('ACTION', json.dumps(action)).replace('\"org.eqntide.Benchmark\", \"/Benchmark\"', json.dumps(service_name) + ', \"/Benchmark\"')
    interface = dbus.Interface(bus.get_object('org.kde.KWin', '/Scripting'), 'org.kde.kwin.Scripting')
    plugin = 'eqntide-benchmark-' + str(time.monotonic_ns())
    try:
        with tempfile.TemporaryDirectory(prefix='eqntide-kwin-') as directory:
            path = Path(directory) / 'inspect.js'
            path.write_text(source)
            number = bus.call_blocking('org.kde.KWin', '/Scripting', 'org.kde.kwin.Scripting', 'loadScript', 'ss', (str(path), plugin))
            dbus.Interface(bus.get_object('org.kde.KWin', f'/Scripting/Script{number}'), 'org.kde.kwin.Script').run()
            deadline = time.monotonic() + 5
            while not result and time.monotonic() < deadline:
                GLib.MainContext.default().iteration(False)
                time.sleep(.01)
            if not result:
                raise RuntimeError('KWin script did not return window state')
            return result[0]
    finally:
        interface.unloadScript(plugin)
        receiver.remove_from_connection()
        del name


if __name__ == '__main__':
    print(json.dumps(kwin(), indent=2))
