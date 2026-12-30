"""Run a Linux desktop TikZ replay on a private Xvfb display."""
import argparse
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time


def require(condition, message):
    if not condition:
        raise ValueError(message)


def check_pair(first, second):
    for run in (first, second):
        require(not run["interrupted"], "interrupted run")
        require(run["inserted"] == 5 and run["wheels"] == 32, f"lost input {run['inserted']} {run['wheels']}")
    for field in ("lines", "renderer", "viewport", "scale", "texture", "zoom"):
        require(first[field] == second[field], f"mismatched {field}")
    for field in ("travel", "pan"):
        distance = abs(first[field])
        require(distance > 0 and abs(first[field] - second[field]) <= max(1, distance * .02),
                f"unequal {field}")


def usage(pid):
    root = Path("/proc") / str(pid)
    ticks = (root / "stat").read_text().rsplit(")", 1)[1].split()
    status = (root / "status").read_text().splitlines()
    memory = {line.split(":")[0]: int(line.split()[1]) for line in status
              if line.startswith(("VmRSS:", "VmHWM:"))}
    writes = int((root / "io").read_text().split("write_bytes: ")[1].split()[0])
    return (time.monotonic(), sum(map(int, ticks[11:13])) / os.sysconf("SC_CLK_TCK"),
            memory, writes, sum(map(int, ticks[13:15])) / os.sysconf("SC_CLK_TCK"))


def summary(start, end):
    return dict(cpu=round(100 * (end[1]-start[1]) / (end[0]-start[0]), 2),
                child_ms=round(1000*(end[4]-start[4])), writes=end[3]-start[3], **end[2])


def percentiles(values):
    if not values:
        return None
    return [len(values), statistics.median(values), sorted(values)[math.ceil(.95*len(values))-1]]


def metrics(samples):
    timings = {}
    last = pending = None
    for item in samples:
        kind, timestamp = item["kind"], item["elapsed_us"]
        if kind.startswith("input-") and pending is None:
            pending = timestamp
        if kind == "tikz-frame":
            if last is not None:
                timings.setdefault("interval", []).append(timestamp-last)
            if pending is not None:
                timings.setdefault("input_to_ui", []).append(timestamp-pending)
                pending = None
            last = timestamp
        if kind not in ("tikz-frame", "tikz-action", "tikz-scroll") and (
                kind.startswith("tikz-") or kind == "ui-work"):
            timings.setdefault(kind, []).append(item["duration_us"])
    return {key: percentiles(values) for key, values in timings.items()}


def replay(binary, renderer, lines, idle, root):
    report = root / "diagnostics.json"
    config = root / "config/eqntide/cwl"
    config.mkdir(parents=True)
    (config / "fixture.cwl").write_text("".join(
        f"\\fixture{chr(97+i//100)}{chr(97+i//10%10)}{chr(97+i%10)}\n" for i in range(1000)))
    env = dict(os.environ, XDG_CONFIG_HOME=str(root/"config"), XDG_DATA_HOME=str(root/"data"),
               XDG_STATE_HOME=str(root/"state"), XDG_RUNTIME_DIR=str(root),
               EQNTIDE_SCROLL_FIXTURE="1", EQNTIDE_IDLE_REPORT=str(report), EQNTIDE_TIKZ_LINES=str(lines),
               XDG_SESSION_TYPE="x11", WINIT_UNIX_BACKEND="x11")
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("EQNTIDE_GPU_PROFILE", None)
    env.pop("EQNTIDE_RENDERER", None)
    process = subprocess.Popen([binary, "--"+renderer], env=env, stdout=subprocess.DEVNULL)
    helper = None
    traces = []
    counts = {}
    result = dict(lines=lines, renderer=renderer, interrupted=False)

    def send(*args):
        return subprocess.check_output(["xdotool", *map(str, args)], timeout=10, text=True).strip()

    def checkpoint():
        previous = report.stat().st_ino if report.exists() else None
        checkpoint_env = env.copy()
        checkpoint_env.pop("EQNTIDE_IDLE_REPORT")
        subprocess.run([binary, "--idle-report"], env=checkpoint_env, stdout=subprocess.DEVNULL,
                       check=True, timeout=10)
        for _ in range(200):
            if report.exists() and report.stat().st_ino != previous:
                break
            time.sleep(.02)
        else:
            raise RuntimeError("missing desktop checkpoint")
        buckets = json.loads(report.read_text())["buckets"].values()
        traces[:] = [sample for bucket in buckets for sample in bucket.get("traces", [])]
        counts.clear()
        for bucket in buckets:
            for key, count in bucket["counts"].items():
                if key.startswith("cause:"):
                    continue
                counts[key] = counts.get(key, 0)+count
        require(not counts.get("trace-truncated"), "truncated replay")
        return [bucket["state"] for bucket in buckets if bucket["state"]][-1]

    def latest(kind="tikz-frame"):
        return next(item["detail"] for item in reversed(traces) if item["kind"] == kind)

    def phase(name, action, settle=.22, until=None):
        offset = len(traces)
        before = usage(process.pid)
        action()
        time.sleep(settle)
        if until is not None:
            for _ in range(20):
                checkpoint()
                if until():
                    break
                time.sleep(.25)
        cost = summary(before, usage(process.pid))
        state = checkpoint()
        result[name] = dict(**cost, **metrics(traces[offset:]))
        require(state["focused"] and send("getwindowfocus") == window, "interrupted run")
        return latest()

    try:
        window = send("search", "--sync", "--onlyvisible", "--all", "--pid", process.pid,
                      "--name", "EqnTide").splitlines()[0]
        send("windowfocus", "--sync", window)
        time.sleep(.8)
        state = checkpoint()
        width, height = state["viewport"]
        scale = state["pixels_per_point"]
        gpu = next((root/"data").rglob("desktop_gpu.log"), None)
        result.update(viewport=[width, height], scale=scale,
                      gpu=gpu.read_text().strip() if gpu else None)
        initial = latest()
        require(initial["vocab"] >= 1000, "CWL fixture unavailable")
        result["cold"] = metrics(traces)
        send("mousemove", "--window", window, round(width*.23*scale), round(height*.35*scale),
             "click", "1", "key", "ctrl+Home", "Down")
        time.sleep(.15)
        checkpoint()
        opened = phase("completion", lambda: send("key", "--delay", 50, "backslash", "Down", "Up"))
        require(opened["popup"], f"missing completion {opened}")
        edited = phase("editing", lambda: send("key", "--delay", 45, "d", "r", "Return"))
        result["inserted"] = edited["length"]-initial["length"]
        restored = phase("history", lambda: send("key", "--delay", 35, "BackSpace", "BackSpace",
                         "BackSpace", "BackSpace", "BackSpace", "Tab", "ctrl+z"))
        require(restored["length"] == initial["length"], f"edit mismatch {restored} {initial}")
        start_y = latest("tikz-scroll")
        phase("scroll", lambda: send("click", "--repeat", 10, "--delay", 30, "5"), .45)
        result["travel"] = round(start_y-latest("tikz-scroll"), 2)
        x, y = (round(value*scale) for value in latest("tikz-action"))
        phase("cancel", lambda: send("mousemove", "--window", window, x, y,
                                   "key", "ctrl+Return", "sleep", ".06", "click", "1"), .35)
        require(counts.get("tikz-stop", 0) and not latest()["busy"], "Stop missed")
        ready = phase("preview", lambda: send("key", "ctrl+Return"), 1.2,
                      until=lambda: not latest()["busy"])
        require(ready["texture"] and not ready["error"], f"preview failed {ready}")
        result["texture"] = ready["texture"]
        x, y = round(width*.74*scale), round(height*.45*scale)
        zoom = phase("zooming", lambda: send("mousemove", "--window", window, x, y,
                     "keydown", "ctrl", "click", "--repeat", 6, "--delay", 45, "4", "keyup", "ctrl"))
        result["zoom"] = round(zoom["zoom"], 2)
        require(result["zoom"] > 1, "lost zoom")
        moved = phase("drag", lambda: send("mousedown", 1, "sleep", ".06", "mousemove_relative",
                      30, 10, "sleep", ".06", "mousemove_relative", 30, 10, "sleep", ".06", "mouseup", 1))
        result["pan"] = round(moved["pan"][0]-zoom["pan"][0], 2)
        result["wheels"] = counts.get("input-wheel", counts.get("delivered-wheel", 0))
        result["counts"] = counts.copy()
        if idle:
            send("mousemove", "--window", window, 5, 5)
            for name in ("focused", "unfocused", "hidden"):
                if name == "unfocused":
                    helper = subprocess.Popen(["xmessage", "-buttons", "OK", "focus"])
                    other = send("search", "--sync", "--onlyvisible", "--name", "xmessage").splitlines()[0]
                    send("windowfocus", other)
                if name == "hidden":
                    helper.terminate()
                    helper.wait(timeout=3)
                    helper = None
                    send("windowfocus", "--sync", window)
                    # Click status-bar Back-to-Editor button at bottom-left to hide TikZ behind Editor.
                    send("mousemove", "--window", window, round(28 * scale), round((height - 20) * scale), "click", "1")
                    send("mousemove", "--window", window, 5, 5)
                time.sleep(1)
                checkpoint()
                previous = counts.copy()
                offset = len(traces)
                start = usage(process.pid)
                time.sleep(idle)
                result[name] = summary(start, usage(process.pid))
                state = checkpoint()
                require(state["focused"] == (name != "unfocused"), "wrong focus state")
                result[name]["focus"] = state["focused"]
                if name == "hidden":
                    require(not any(row["kind"] == "tikz-frame" for row in traces[offset:]),
                            "TikZ tab still visible")
                result[name]["work"] = {key: count-previous.get(key, 0)
                                        for key, count in counts.items() if count != previous.get(key, 0)}
        check_pair(result, result)
        return result
    finally:
        try:
            if helper is not None and helper.poll() is None:
                helper.terminate()
                helper.wait(timeout=3)
        finally:
            process.terminate()
            process.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--renderer", choices=["software", "wgpu", "glow"], default="software")
    parser.add_argument("--lines", type=int, choices=[100, 1000, 5000], default=1000)
    parser.add_argument("--idle", type=int, default=0)
    parser.add_argument("--private-display", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if not args.private_display:
        os.execvp("xvfb-run", ["xvfb-run", "-a", "-s", "-screen 0 1600x1000x24",
                               sys.executable, *sys.argv, "--private-display"])
    with tempfile.TemporaryDirectory(prefix="eqtikz-") as temp:
        print(json.dumps(replay(args.binary.resolve(), args.renderer, args.lines, args.idle, Path(temp))))
