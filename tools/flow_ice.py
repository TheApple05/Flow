"""Measure vapor, icicles and thaw in a cold spring on a disposable world.

Replaces a floating 32 by 40 patch, changes biome, time, weather and spectator
mode, and advances server time. All water comes from the measured spring.
"""

import argparse
import json
from pathlib import Path
import re

from flow_basin import Client, require
from flow_cove_run import status
from flow_drift import marks
from flow_review import feedback


def run(c, report, folder):
    require(c.call("state")["gamemode"] == "creative", "requires fresh creative world")
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 190 0.5 0 90")
    c.call("wait-for", "loaded", "--timeout", 60)
    for cmd in (
        "weather clear 800", "time set noon", "flowstyle realistic",
        "flowstyle quality high", "flowstyle drift 0", "flowstyle effect droplets true",
        "fill -16 172 -20 15 179 19 stone",
        "fill -16 180 -20 15 189 19 air",
        "fill -6 176 -4 6 176 6 gravel",
        "fill -6 177 -4 6 179 6 water",
        "fill -6 180 -5 6 187 -5 deepslate",
        "fill -5 183 -4 5 186 -2 andesite",
        "fill -5 182 -4 -3 182 -2 stone",
        "fill 1 182 -4 2 182 -1 stone",
        "fill 4 183 -1 5 184 0 stone",
        "fill -4 187 -5 5 187 -2 snow_block",
        "fill -5 183 -1 -4 185 0 stone",
        "fillbiome -9 172 -8 9 189 10 snowy_plains",
        "tp @s 0.5 179.9 4.5",
        "flow shore -16 180 -20",
        "flow waves 0", "flow tide false", "flow shoreeffect rain false",
        "flow shoreeffect evaporation false", "flow shoreeffect freeze true",
    ):
        c.command(cmd)
    c.call("look-at", 0.5, 181.8, -2)
    c.call("key", "f1", "tap")

    def measure(name):
        c.call("wait", 14)
        frame = report[name] = {"balance": status(c), "draw": marks(c, False)}
        line = feedback(c, "phases", "Shore phases")
        frame["phases"] = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", line)}
        c.call("screenshot", folder / (name + ".png"))
        require(all(frame["balance"][k] == 0 for k in ("rain", "in", "out", "feed", "edits")),
                "unexpected supply, drainage or edit")
        return frame["phases"]["pendant"], frame["draw"]["icicles"]

    def advance(ticks):
        since = c.call("events", "--limit", 1)["last"]
        c.command(f"tick sprint {ticks}")
        try:
            c.call("wait-for", "chat", "Sprint completed", "--since", since, "--timeout", 50)
        except RuntimeError:
            c.command("tick sprint stop")
            raise

    require(measure("clear") == (0, 0), "unexpected initial deposit")
    require(report["clear"]["balance"]["start"] == 13 * 11 * 3 * 4096, "wrong volume")
    c.command("flow shoreeffect evaporation true")
    advance(240)
    small, visible = measure("first")
    advance(1150)
    c.command("flow shoreeffect evaporation false")
    large, full = measure("grown")
    require(large > small > 0 and full and visible, "ice did not grow")
    c.command("flow shoreeffect freeze false")
    advance(430)
    rest, attached = measure("thaw")
    require(not attached and rest < large // 4, "ice did not melt")
    require(report["thaw"]["balance"]["stored"] == report["grown"]["balance"]["stored"],
            "dripping lost water after evaporation stopped")
    report["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--disposable", required=True, action="store_true")
    args = p.parse_args()
    c = Client(args.ctl, args.socket)
    with args.out.open("x", encoding="utf8") as f:
        report = {}
        try:
            run(c, report, args.out.parent)
        finally:
            print(json.dumps(report, indent=2), file=f)


if __name__ == "__main__":
    main()
