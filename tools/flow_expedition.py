"""Exercise an active cliff, a distant cliff or the intervening ridge in stock Horizon.

The runner extracts a fresh copy and never opens a pre-existing game directory.
The loaded and distant routes can each include three days of real server ticks.
"""

import argparse
import json
from pathlib import Path

from flow_basin import require
from flow_cove_run import discharge, ridge, status, travel
from flow_cove_server import install
from flow_loopback import PLAYERS, instance
from flow_recovery import receipt
from flow_water_check import read


def run(a, result):
    player = a.output / PLAYERS[0]
    world = player / "saves" / "CascadeCove"
    save = world / "horizon-mod-data/flow/shore.bin"
    result.update(build=receipt(a.client), world=install(a.showcase, world),
                  size=a.capture_size, distance=a.render_distance, lod=a.lod,
                  route=a.route, sprint=a.ticks)
    # Use an isolated settings file. Keep generators and players unmodified.
    (player / "horizon-graphics.txt").write_text(
        f"lodDistance:{a.lod}\nlodDiskCacheMiB:0\n", encoding="utf8")
    with instance(a, a.route, PLAYERS[0]) as c:
        if a.route == "ridge":
            ridge(c, result, a.output / "views")
            last = result["return"][-1]["server"]
        else:
            travel(c, result, a.ticks, a.route == "loaded")
            last = result["released"]
            c.call("look-at", 0.5, 113, -9)
            c.call("key", "f1", "tap")
            c.call("wait", 3)
            c.call("screenshot", a.output / "released.png")
    saved = result["saved"] = read(save.read_bytes())
    require(saved["step"] >= last["step"], "saved clock behind server")
    require(saved["remote_steps"] == last["remote_steps"], "departure after return")
    require(saved["mapped"], "saved terrain is missing")
    require(saved["feed"] - last["feed"] == (saved["step"] - last["step"]) * 885,
            "supply mismatch on shutdown")
    with instance(a, "reload", PLAYERS[0]) as c:
        c.call("wait-for", "loaded", "--timeout", 60)
        c.command("gamemode spectator @s")
        c.command("tp @s 2.8 65.1 10.9")
        c.call("wait", 84)
        resumed = result["resumed"] = status(c, travelling=True)
        require(not resumed["distant"] and resumed["mapped"], "no local ownership")
        discharge(saved, resumed)
        c.call("wait", 50)
        end = result["continued"] = status(c, travelling=True)
        require(end["remote_steps"] == resumed["remote_steps"], "remote still charging")
        discharge(resumed, end)
    result["final"] = read(save.read_bytes())
    require(result["final"]["step"] >= end["step"], "second save behind")
    result["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("client", "ctl", "resources", "showcase", "output"):
        p.add_argument("--" + key, required=True, type=Path)
    p.add_argument("--route", choices=("loaded", "distant", "ridge"), required=True)
    p.add_argument("--ticks", type=int, default=0, help="additional server steps, up to 72000")
    p.add_argument("--lod", type=int, choices=(0, 32, 48), default=0)
    a = p.parse_args()
    if not 0 <= a.ticks <= 72000 or (a.route == "ridge" and a.ticks):
        p.error("use --ticks 0..72000 on the distant or loaded route")
    a.capture_size = (1024, 576)
    a.render_distance = 7
    a.lan = True
    a.output.mkdir()
    result = {}
    with (a.output / "travel.json").open("x", encoding="utf8") as out:
        try:
            run(a, result)
        finally:
            print(json.dumps(result, indent=2), file=out)


if __name__ == "__main__":
    main()
