"""Capture normal-speed footage from the offscreen private Cove on a fixed clock.

The game renders every frame. This script does not retime screenshots or use
the capture to measure FPS. Select an unused take name and a fresh report file.
"""

import argparse
import json
import re
import struct
import time
from pathlib import Path

from flow_basin import Client, require, volume
from flow_cove_run import status
from flow_cove_sites import DAM, GATE, SITE_VIEWS

INLAND = ("lake", "creek", "lagoon")
VIEWS = {
    "dam": SITE_VIEWS["dam"],
    **{site: SITE_VIEWS[site] for site in INLAND},
    "curtain": ((8.5, 65, 18.5), (0.5, 67.5, -9.5)),
    "channel": ((2.8, 65.1, 10.9), (0.0, 68.0, -9.6)),
    "impact": ((1.7, 59.8, 0.4), (0.0, 61.5, -6.4)),
    "shelf": ((8.5, 123.5, 0.5), (0.0, 125.0, -8.0)),
    "waterline": ((1.5, 61.42, 16.5), (1.0, 64.0, -8.0)),
    "below": ((2.5, 59, 17.5), (0.0, 63.0, 3.0)),
    "gravel": ((2.5, 59.8, 17.5), (-1.0, 57.5, 11.0)),
    "window": ((2.5, 59.0, 17.5), (1.0, 65.5, 14.0)),
    "estuary": ((12.5, 72, 26.5), (-1.0, 63.0, 8.0)),
    "crest": ((-3.5, 63.2, 11.4), (1.0, 63.0, 27.0)),
    "cliffs": ((12.0, 78.0, 36.0), (0.0, 112.0, -11.0)),
}


def view_clearance(c, point):
    """Reject spectator views in walls, including the edge of the near plane."""
    from math import floor

    x, y, z = point
    here = c.call("state")["player"]["block_pos"]
    require(here == [floor(a) for a in point], f"camera did not reach {point}, at {here}")
    box = (floor(x - .16), floor(y + 1.44), floor(z - .16),
           floor(x + .16), floor(y + 1.80), floor(z + .16))
    cells = c.blocks(box)
    count = (box[3] + 1 - box[0]) * (box[4] + 1 - box[1]) * (box[5] + 1 - box[2])
    # horizon-ctl returns only non-air cells of this loaded box.
    visible = {s.split("[")[0] for s in cells.values()}
    if len(cells) < count:
        visible.add("air")
    clear = {"air", "cave_air", "water", "bubble_column", "seagrass", "tall_seagrass",
             "kelp", "kelp_plant"}
    require(not visible - clear, f"blocked view at {point} by {sorted(visible - clear)}")
    return sorted(visible)


def record(c, opts, report):
    require(c.call("state").get("player"), "enter the disposable Cove first")
    if opts.style == "stock":
        return capture(c, opts, report)
    style = "smooth" if opts.style == "geometry" else opts.style
    optics = opts.style != "geometry"
    previous, old_caustics = view_settings(c)
    caustics = old_caustics if opts.caustics is None else opts.caustics == "on"
    try:
        c.command("flowstyle " + style)
        c.command("flowstyle quality " + opts.quality)
        if optics != previous[2]:
            c.command("flowstyle effect optics " + str(optics).lower())
        if caustics != old_caustics:
            c.command("flowstyle effect caustics " + str(caustics).lower())
        actual, lights = view_settings(c)
        require(
            actual == (style, opts.quality, optics), "renderer settings did not apply"
        )
        require(lights == caustics, "caustics setting did not apply")
        report["optics"] = optics
        report["caustics"] = optics and style != "off" and lights
        return capture(c, opts, report)
    finally:
        c.command("flowstyle " + previous[0])
        c.command("flowstyle quality " + previous[1])
        if optics != previous[2]:
            c.command("flowstyle effect optics " + str(previous[2]).lower())
        if caustics != old_caustics:
            c.command("flowstyle effect caustics " + str(old_caustics).lower())
        require(
            view_settings(c) == (previous, old_caustics),
            "could not restore original view",
        )


def settings(c):
    return view_settings(c)[0]


def view_settings(c):
    # A client command can acknowledge before its chat line is delivered.
    # Only accept the new status, never an earlier value still on screen.
    marker = c.call("events", "--limit", 1)["last"]
    c.command("flowstyle status")
    c.call("wait-for", "chat", "disabled effects", "--since", marker, "--timeout", 8)
    for event in c.call("events", "--since", marker)["events"]:
        if event["event"] != "chat":
            continue
        line = event["text"]
        m = re.search(r"Flow · (\w+) · quality (\w+) .*disabled effects (.+)", line)
        if m:
            disabled = m[3].split(", ")
            return (m[1], m[2], "optics" not in disabled), "caustics" not in disabled
    raise RuntimeError("cannot read Flow client settings")


def reservoir(c, *, measured=True):
    """Use client block states. A falling stock block has no finite amount."""
    cells = c.blocks(DAM)
    downstream = [
        p
        for p, name in cells.items()
        if p[0] > GATE[0] and name.split("[")[0] == "water"
    ]
    panel = sum(
        cells.get((GATE[0], y, z), "").startswith("spruce_planks")
        for y in range(GATE[1], GATE[4] + 1)
        for z in range(GATE[2], GATE[5] + 1)
    )
    result = {"panel": panel, "downstream_cells": len(downstream)}
    if measured:
        wet = volume(cells)
        result.update(
            eighths=sum(wet.values()),
            downstream_eighths=sum(n for p, n in wet.items() if p[0] > GATE[0]),
        )
    return result


def open_on_clock(c, opts, report, path, end):
    """Hold on a complete frame so both runs open on the same export tick."""
    c.call("export", "step", opts.fps)
    while time.monotonic() < end:
        s = c.call("export", "status")
        require(s["active"] and Path(s["path"]).resolve() == path, "lost dam take")
        if s["held"] and not s["queued"] and s["frames_submitted"] == opts.fps:
            break
        time.sleep(0.2)
    else:
        raise RuntimeError("export did not hold before the dam opened")
    if opts.style == "stock":
        c.command("fill " + " ".join(map(str, GATE)) + " air replace spruce_planks")
    else:
        c.command("flow show open")
    report["open_after_frames"] = opts.fps
    c.call("export", "step", opts.frames - opts.fps)


def capture(c, opts, report):
    c.command("gamemode spectator @s")
    c.command("time set " + ("12200" if opts.light == "sunset" else opts.light))
    c.command("weather " + opts.weather + " 600")
    start, target = VIEWS[opts.view]
    c.command("tp @s " + " ".join(map(str, start)))
    c.call("wait", 8)
    c.call("wait-for", "loaded", "--timeout", 50)
    c.call("look-at", *target)
    c.call("wait", 100)
    report.update(
        eye_volume=view_clearance(c, start),
        view=opts.view,
        style=opts.style,
        quality=opts.quality,
        light=opts.light,
        weather=opts.weather,
        position=start,
        look_at=target,
        source="Horizon live offscreen export",
        size=opts.size,
        frames=opts.frames,
        fps=opts.fps,
    )
    dam = opts.view == "dam"
    if dam:
        report["closed"] = start_water = reservoir(c)
        require(
            start_water["eighths"] == 4488 and start_water["panel"] == 15,
            "use a fresh closed Cove reservoir",
        )
    elif opts.style != "stock":
        report["before"] = status(c, travelling=opts.view in INLAND)
        if opts.view in INLAND:
            from flow_boats import observer

            report["terrain"] = observer(c, "flowstyle terrain", "inland=")
    require(not c.call("export", "status")["active"], "another take is open")
    since = c.call("events", "--limit", 1)["last"]
    job = c.call(
        "export",
        "start",
        opts.name,
        "--size",
        opts.size,
        "--fps",
        opts.fps,
        "--frames",
        opts.frames,
        "--format",
        "png",
        *(["--hold"] if dam else []),
    )
    path = Path(job["path"]).resolve()
    try:
        end = time.monotonic() + max(90, opts.frames)
        if dam:
            open_on_clock(c, opts, report, path, end)
        while time.monotonic() < end:
            state = c.call("export", "status")
            if not state["active"]:
                break
            require(Path(state["path"]).resolve() == path, "unexpected export session")
            time.sleep(0.4)
        else:
            raise RuntimeError("capture exceeded deadline")
    finally:
        state = c.call("export", "status")
        if state["active"] and Path(state["path"]).resolve() == path:
            c.call("export", "stop")
    events = c.call("events", "--since", since)["events"]
    finished = [
        x
        for x in events
        if x["event"] == "export" and x.get("frames_written") == opts.frames
    ]
    require(finished and finished[-1].get("ok") is True, "capture failed or incomplete")
    sizes = set()
    for n in range(opts.frames):
        file = path / f"frame_{n:06d}.png"
        with file.open("rb") as f:
            header = f.read(24)
        require(header[:8] == b"\x89PNG\r\n\x1a\n", "corrupt PNG")
        sizes.add(struct.unpack(">II", header[16:24]))
    require(sizes == {tuple(map(int, opts.size.split("x")))}, "size mismatch")
    require(
        len(list(path.glob("frame_*.png"))) == opts.frames, "unexpected frame count"
    )
    report["written"] = len(list(path.glob("frame_*.png")))
    if dam:
        c.call("wait", 6)
        report["open"] = finish = reservoir(c, measured=opts.style != "stock")
        require(finish["panel"] == 0, "panel still closed")
        if opts.style != "stock":
            report["server"] = server = c.status()
            require(
                server["units"] == finish["eighths"] == 4488, "water budget mismatch"
            )
            require(
                finish["downstream_eighths"] > start_water["downstream_eighths"],
                "no downstream arrival",
            )
            c.command("flow show close")
            c.call("wait", 18)
            report["reclosed"] = closed = reservoir(c)
            require(
                closed["panel"] == 15 and closed["eighths"] == 4488, "unsafe closure"
            )
    elif opts.style != "stock":
        report["after"] = status(c, travelling=opts.view in INLAND)
        if opts.frames > opts.fps:
            require(
                report["after"]["step"] > report["before"]["step"],
                "water stopped during capture",
            )
    print(path, flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--name", required=True)
    p.add_argument("--report", type=Path, required=True)
    p.add_argument("--view", choices=VIEWS, default="curtain")
    p.add_argument(
        "--caustics",
        choices=("on", "off"),
        help="temporarily override moving bed highlights",
    )
    p.add_argument(
        "--light", choices=("day", "noon", "sunset", "midnight"), default="noon"
    )
    p.add_argument("--weather", choices=("clear", "rain", "thunder"), default="clear")
    p.add_argument(
        "--style",
        choices=("smooth", "realistic", "voxel", "geometry", "off", "stock"),
        default="smooth",
    )
    p.add_argument(
        "--quality",
        choices=("auto", "potato", "low", "balanced", "high", "cinematic"),
        default="auto",
    )
    p.add_argument(
        "--size", choices=("960x540", "1280x720", "1920x1080"), default="1280x720"
    )
    p.add_argument("--fps", type=int, choices=(20, 24, 30, 60), default=24)
    p.add_argument("--frames", type=int, default=96)
    p.add_argument("--disposable", action="store_true", required=True)
    opts = p.parse_args()
    if opts.caustics and opts.style in ("stock", "off", "geometry"):
        p.error("a caustics comparison requires a water style with optics")
    require(
        1 <= opts.frames <= 480 and re.fullmatch("[a-zA-Z0-9_-]{1,40}", opts.name),
        "check clip name and length",
    )
    if opts.view == "dam":
        require(
            opts.frames >= opts.fps * 3,
            "allow one second before opening and at least two seconds of flow",
        )
    with opts.report.open("x", encoding="utf8") as output:
        result = {}
        try:
            record(Client(opts.ctl, opts.socket), opts, result)
            result["ok"] = True
        finally:
            json.dump(result, output, indent=2)
            output.write("\n")


if __name__ == "__main__":
    main()
