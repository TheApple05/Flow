"""Watch a cherry canopy over a managed test pool and check the water ledger.

Changes a disposable creative save in (-20,172,-21)..(20,189,21).
Run with the stock control socket. Compare bare, shaded and disabled shots.
"""

import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require, volume
from flow_cove_run import status


def marks(c, ordinary):
    token = "stream=" if ordinary else "drift="
    since = c.call("events", "--limit", 1)["last"]
    c.command("flowstyle status")
    c.call("wait-for", "chat", token, "--since", since, "--timeout", 8)
    for e in c.call("events", "--since", since)["events"]:
        if e["event"] == "chat" and token in e["text"]:
            counts = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", e["text"])}
            if ordinary:
                return {"drift": counts["stream"], "held": counts["snags"], "rings": counts["circles"]}
            require(counts.keys() >= {"step", "quads", "drift", "held", "rings"},
                    "incomplete drift diagnostics")
            return counts
    raise AssertionError("missing drift diagnostics")


def stock(c):
    cells = volume(c.blocks((-8, 177, -8, 8, 179, 8)))
    require(len(cells) == 17 * 17 * 3 and min(cells.values()) == 8, "changed stock levels")
    return {"stored": sum(cells.values()) * 512, "unit": "1/4096 block"}


def run(c, report, folder, ordinary):
    report["ordinary_water"] = ordinary
    observe = stock if ordinary else status
    require(c.call("state")["gamemode"] == "creative", "requires a fresh creative world")
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 190 0.5 0 90")
    c.call("wait-for", "loaded", "--timeout", 60)
    for cmd in (
        "weather clear 800",
        "time set noon",
        "flowstyle smooth",
        "flowstyle quality high",
        # A high-quality view covers 33 columns, including the outer
        # border. Isolate that whole footprint at both camera positions.
        "flowstyle drift 0",
        "fill -20 172 -21 20 179 21 stone",
        "fill -20 180 -21 20 189 21 air",
        "fill -8 176 -8 8 176 8 sand",
        "fill -8 177 -8 8 179 8 water",
        "flow shore -16 180 -20",
        "flow tide false",
        "flow waves 0",
        "flow shoreeffect rain false",
        "flow shoreeffect evaporation false",
        "tp @s 0.5 180.7 4.25",
    ):
        if not (ordinary and cmd.startswith("flow ")):
            c.command(cmd)
    c.call("look-at", 0, 180, 0)
    c.call("wait", 50)
    c.command("flowstyle drift 100")
    c.call("key", "f1", "tap")
    c.call("wait", 50)
    before = report["before"] = observe(c)
    report["bare"] = marks(c, ordinary)
    require(before["stored"] == 17 * 17 * 3 * 4096, "pool volume")
    c.call("screenshot", folder / "bare.png")
    require(report["bare"]["drift"] == 0, "unexpected activity above a deep bare pool")
    for line in (
        "fill -7 183 -6 0 183 2 cherry_leaves[persistent=true]",
        "fill 1 183 -6 6 183 2 oak_leaves[persistent=true]",
    ):
        c.command(line)
    steps = report["canopy"] = []
    for _ in range(10):
        c.call("wait", 15)
        steps.append(marks(c, ordinary))
    require(0 < steps[-1]["drift"] <= 26, "no drift below leaves or budget exceeded")
    c.call("screenshot", folder / "canopy.png")
    if ordinary:
        c.command("tp @s 2.5 180.7 4.25")
        c.call("look-at", 0, 180, 0)
    else:
        c.command("flow splash 0 179 0")
    c.call("wait", 9)
    name = "recentered" if ordinary else "impact"
    report[name] = marks(c, ordinary)
    c.call("screenshot", folder / (name + ".png"))
    require(report[name]["drift"] > 0, "particles lost across the change")
    c.command("flowstyle drift 0")
    c.call("wait", 8)
    report["off"] = marks(c, ordinary)
    require(report["off"]["drift"] == report["off"]["rings"] == 0, "surviving drift")
    c.call("screenshot", folder / "off.png")
    c.command("flowstyle drift 10")
    c.call("wait", 40)
    report["reduced"] = marks(c, ordinary)
    require(0 < report["reduced"]["drift"] <= 3, "density override failed")
    c.command("flowstyle quality potato")
    c.call("wait", 12)
    report["potato"] = marks(c, ordinary)
    require(report["potato"]["drift"] == 0, "potato still gathering canopy data")
    after = report["after"] = observe(c)
    require(before["stored"] == after["stored"] and (ordinary or before["edits"] == after["edits"]),
            "client density or canopy changed the water balance")
    report["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--ordinary", action="store_true", help="use stock water and only local Flow commands")
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--disposable", action="store_true", required=True)
    args = p.parse_args()
    c = Client(args.ctl, args.socket)
    with args.out.open("x", encoding="utf8") as f:
        report = {}
        try:
            run(c, report, args.out.parent, args.ordinary)
        finally:
            print(json.dumps(report, indent=2), file=f)


if __name__ == "__main__":
    main()
