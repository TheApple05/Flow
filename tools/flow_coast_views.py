"""Inspect live water from fixed cameras in a fresh copy of the public Cove.

Uses the unmodified client's control protocol. Frames are for visual review.
No frame timing or video export runs in this test. The solver remains live.
"""

import argparse
import json
from pathlib import Path

from flow_basin import require
from flow_cove_run import discharge, status
from flow_cove_server import install
from flow_loopback import PLAYERS, instance
from flow_recovery import receipt
from flow_take import VIEWS, settings, view_clearance
from flow_water_check import read


def views(c, output, result):
    for command in ("gamemode spectator @s", "weather clear 800", "time set noon"):
        c.command(command)
    c.call("key", "f1", "tap")
    c.call("wait", 60)
    initial = result["initial"] = settings(c)
    require(initial[0] == "smooth", f"default style {initial}")
    frames = result["frames"] = []
    for style, angles in (
        ("smooth", ("curtain", "below", "window", "crest", "estuary", "waterline", "cliffs")),
        ("realistic", ("below", "crest", "curtain")),
        ("voxel", ("below", "crest", "curtain")),
        ("geometry", ("below", "crest")),
    ):
        setting = "smooth" if style == "geometry" else style
        c.command("flowstyle " + setting)
        c.command("flowstyle quality high")
        c.command("flowstyle effect optics " + str(style != "geometry").lower())
        expect = (setting, "high", style != "geometry")
        actual = settings(c)
        require(actual == expect, f"wanted {expect}, got {actual}")
        for view in angles:
            position, target = VIEWS[view]
            c.command("time set noon")
            c.command("tp @s " + " ".join(str(v) for v in position))
            c.call("wait", 8)
            c.call("wait-for", "loaded", "--timeout", 60)
            c.call("look-at", *target)
            c.call("wait", 48)
            row = status(c)
            name = style + "-" + view
            eye = view_clearance(c, position)
            c.call("screenshot", output / (name + ".png"))
            frames.append(dict(name=name, position=position, target=target, settings=actual,
                               water=row, eye_volume=eye))
    last = [r["water"] for r in frames]
    result["continuous_steps"] = sum(discharge(a, b) for a, b in zip(last, last[1:]))
    require(all(r["edits"] == last[0]["edits"] for r in last), "unexpected volume edits")
    c.command("flowstyle reset")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("client", "ctl", "resources", "showcase", "output"):
        p.add_argument("--" + key, required=True, type=Path)
    a = p.parse_args()
    a.lan = True
    a.capture_size = (1024, 576)
    a.render_distance = 7
    a.output.mkdir()
    world = a.output / PLAYERS[0] / "saves" / "CascadeCove"
    result = dict(build=receipt(a.client), world=install(a.showcase, world),
                  size=a.capture_size, distance=a.render_distance, fps_cap=24)
    with (a.output / "coast.json").open("x", encoding="utf8") as out:
        try:
            with instance(a, "coast", PLAYERS[0]) as c:
                views(c, a.output, result)
            saved = result["saved"] = read((world / "horizon-mod-data/flow/shore.bin").read_bytes())
            require(saved["step"] >= result["frames"][-1]["water"]["step"], "save lagged")
            result["ok"] = True
        finally:
            print(json.dumps(result, indent=2), file=out)


if __name__ == "__main__":
    main()
