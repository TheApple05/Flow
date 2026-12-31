#!/usr/bin/env python3
"""Exercise ocean exchange, spring diversion and a pressure fountain on a live owner.

    python tools/flow_living.py --ctl PATH --socket ENDPOINT --disposable --out run.json

Start an isolated flat creative Overworld with commands enabled. This changes
the camera to spectator, overwrites three rigs within (-6,199,-1)..(8,229,1)
and replaces the active Flow region. Each rig is independent of the previous
one. The last region stays active for inspection. Use a fresh output path.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

from flow_basin import Client, require, volume


def rig(owner, box, channels):
    x1, y1, _, x2, y2, _ = box
    owner.command(f"fill {x1-1} {y1-1} -1 {x2+1} {y2+1} 1 bedrock")
    owner.command(f"fill {x1} {y1} 1 {x2} {y2} 1 barrier")
    for a, b, c, d in channels:
        owner.command(f"fill {a} {b} 0 {c} {d} 0 air")
    owner.command("flow region " + " ".join(map(str, box)))
    owner.call("wait", 8)
    start = owner.status()
    require(start["units"] == start["springs"] == start["supplied"] == start["returned"] == 0,
            f"expected a fresh, empty region: {start}")
    # Verify the partition as well as the open cells. A missing block in a
    # riser wall could let the fountain test pass by gravity alone.
    blocks = owner.blocks(box)
    for x in range(x1, x2 + 1):
        for y in range(y1, y2 + 1):
            opened = any(a <= x <= c and b <= y <= d for a, b, c, d in channels)
            require(blocks.get((x, y, 0)) == (None if opened else "bedrock"),
                    f"unexpected geometry at {(x, y, 0)}")


def sample(owner, box, report, name, ticks, *, added=0, stable=False):
    owner.call("wait", ticks)
    status = owner.status()
    blocks = owner.blocks(box)
    water = volume(blocks)
    report[name] = dict(status, client_units=sum(water.values()))
    require(status["units"] == added + status["supplied"] - status["returned"],
            f"{name} failed volume accounting: {status}")
    # Chat and the client block snapshot can be several frames apart.
    if stable:
        require(sum(water.values()) == status["units"], f"{name} client volume mismatch")
    return status, blocks, water


def canal(owner, report):
    box = (0, 200, 0, 7, 202, 0)
    rig(owner, box, [(0, 200, 0, 201), (2, 200, 4, 201), (6, 200, 7, 201)])
    owner.command("flow ocean 0 200 0")
    _, _, water = sample(owner, box, report, "ocean", 12, stable=True)
    require(water == {(0, 200, 0): 8}, "isolated ocean did not reach its set level")
    owner.command("setblock 0 201 0 water")
    returned, _, water = sample(owner, box, report, "return", 12, added=8, stable=True)
    require(returned["returned"] == 8 and water == {(0, 200, 0): 8},
            "ocean failed to absorb the extra block")
    owner.command("setblock 1 200 0 air")
    opened, _, water = sample(owner, box, report, "canal", 76, added=8)
    report["canal"]["downstream"] = sum(v for (x, _, _), v in water.items() if x >= 2)
    require(opened["supplied"] > 8 and (4, 200, 0) in water and max(p[0] for p in water) == 4,
            "ocean did not feed the first reach or leaked into the annex")
    owner.command("setblock 1 200 0 bedrock")
    sealed, blocks, water = sample(owner, box, report, "sealed", 32, added=8, stable=True)
    finite = sum(v for (x, _, _), v in water.items() if x >= 2)
    report["sealed"]["downstream"] = finite
    require(blocks.get((1, 200, 0)) == "bedrock" and finite > 0, "missing gate or canal")
    owner.command("setblock 5 200 0 air")
    after, _, water = sample(owner, box, report, "annex", 60, added=8, stable=True)
    downstream = sum(v for (x, _, _), v in water.items() if x >= 2)
    report["annex"].update(downstream=downstream, annex=sum(
        v for (x, _, _), v in water.items() if x >= 6))
    require((6, 200, 0) in water and downstream == finite and after["springs"] == 1
            and after["steps"] > sealed["steps"] and after["supplied"] == sealed["supplied"]
            and after["returned"] == sealed["returned"], "sealed canal exchanged water")


def diversion(owner, report):
    box = (-5, 210, 0, 5, 217, 0)
    rig(owner, box, [(0, 217, 0, 217), (-2, 216, 0, 216),
                     (-2, 212, -2, 215), (2, 212, 2, 216),
                     (-5, 210, -2, 211), (2, 210, 5, 211)])
    owner.command("flow spring 0 217 0")
    _, _, water = sample(owner, box, report, "spring", 60)
    require((-2, 210, 0) in water and all(x <= 0 for x, _, _ in water),
            "spring failed to feed only the left basin")
    owner.command("setblock 0 217 0 bedrock")
    blocked, blocks, _ = sample(owner, box, report, "blocked", 20, stable=True)
    require(blocks.get((0, 217, 0)) == "bedrock", "spring obstruction failed")
    owner.command("setblock 1 216 0 air")
    owner.command("setblock -1 216 0 bedrock")
    turned, blocks, water = sample(owner, box, report, "turned", 36, stable=True)
    left = sum(v for (x, _, _), v in water.items() if x <= -2)
    right = sum(v for (x, _, _), v in water.items() if x >= 2)
    report["turned"].update(left=left, right=right)
    require(blocks.get((-1, 216, 0)) == "bedrock" and turned["steps"] > blocked["steps"]
            and blocked["springs"] == turned["springs"] == 1
            and turned["supplied"] == blocked["supplied"] and turned["units"] == blocked["units"],
            "spring did not remain registered and dormant while obstructed")
    owner.command("setblock 0 217 0 air")
    resumed, _, water = sample(owner, box, report, "diverted", 60)
    final_left = sum(v for (x, _, _), v in water.items() if x <= -2)
    final_right = sum(v for (x, _, _), v in water.items() if x >= 2)
    report["diverted"].update(left=final_left, right=final_right)
    require(resumed["supplied"] > turned["supplied"] and resumed["springs"] == 1
            and left == final_left and final_right > right and (2, 210, 0) in water,
            "spring failed to resume exclusively down its new channel")


def fountain(owner, report):
    # Reproduce the pressure-fed fountain regression from hydraulics.rs.
    # The only access to the collector is the elevated spillway at y=224.
    box = (0, 221, 0, 7, 228, 0)
    rig(owner, box, [(0, 222, 5, 222), (0, 223, 0, 226), (5, 223, 5, 228),
                     (6, 224, 7, 224), (7, 221, 7, 223)])
    owner.call("look-at", 4, 224, 0.5)
    owner.command("fill 0 222 0 5 222 0 water")
    _, _, water = sample(owner, box, report, "primed", 12, added=48, stable=True)
    pipe = {(x, 222, 0): 8 for x in range(6)}
    require(water == pipe, "primed pipe leaked before head was applied")
    owner.command("fill 0 223 0 0 226 0 water")
    expected = {**pipe, (0, 223, 0): 8, (5, 223, 0): 8, (7, 221, 0): 8, (7, 222, 0): 8}
    for _ in range(16):
        after, _, water = sample(owner, box, report, "fountain", 24, added=80, stable=True)
        require(after["supplied"] == after["returned"] == after["springs"] == 0,
                "unexpected source or drain in pressure rig")
        report["fountain"]["collected"] = sum(v for (x, _, _), v in water.items() if x == 7)
        if water == expected:
            return
    raise RuntimeError(f"pressure did not lift and spill exactly two blocks: {water}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ctl", required=True, type=Path)
    parser.add_argument("--socket", required=True)
    parser.add_argument("--disposable", action="store_true", required=True,
                        help="confirm this is an isolated disposable test world")
    parser.add_argument("--out", type=Path, required=True, help="new JSON report path")
    args = parser.parse_args()
    owner = Client(args.ctl, args.socket)
    report = {"ok": False}
    with args.out.open("x", encoding="utf-8") as target:
        try:
            state = owner.call("state")
            require(state["player"] and state["dimension"] in ("minecraft:overworld", "overworld")
                    and state["gamemode"] in ("creative", "spectator"),
                    "open an isolated creative or spectator Overworld first")
            if state["gamemode"] != "spectator":
                owner.command("gamemode spectator @s")
                owner.call("wait", 5)
            require(owner.call("state")["gamemode"] == "spectator", "spectator mode failed")
            owner.command("tp @s 0.5 216 14.5")
            owner.call("wait", 5)
            owner.call("wait-for", "loaded", "--timeout", 45)
            require(owner.call("state")["player"]["block_pos"] == [0, 216, 14],
                    "teleport failed")
            owner.command("flow auto false")
            canal(owner, report)
            diversion(owner, report)
            fountain(owner, report)
            report["ok"] = True
        except (RuntimeError, OSError, subprocess.TimeoutExpired, KeyError) as error:
            report["error"] = str(error)
            raise
        finally:
            result = json.dumps(report, sort_keys=True)
            target.write(result + "\n")
            print(result)


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, subprocess.TimeoutExpired, KeyError) as error:
        sys.exit(f"Flow living water: {error}")
