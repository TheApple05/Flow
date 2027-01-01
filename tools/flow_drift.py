"""Watch a cherry canopy over a managed test pool and check the water ledger.

Changes a disposable creative save in (-16,172,-20)..(15,189,19).
Run with the stock control socket. Compare bare, shaded and disabled shots.
"""

import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require
from flow_cove_run import status


def marks(c):
    since = c.call("events", "--limit", 1)["last"]
    c.command("flowstyle status")
    c.call("wait-for", "chat", "drift=", "--since", since, "--timeout", 8)
    for e in c.call("events", "--since", since)["events"]:
        if e["event"] == "chat" and "drift=" in e["text"]:
            counts = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", e["text"])}
            require(counts.keys() >= {"step", "quads", "drift", "held", "rings"},
                    "incomplete drift diagnostics")
            return counts
    raise AssertionError("missing drift diagnostics")


def run(c, report, folder):
    require(c.call("state")["gamemode"] == "creative", "requires a fresh creative world")
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 190 0.5 0 90")
    c.call("wait-for", "loaded", "--timeout", 60)
    for cmd in (
        "weather clear 800",
        "time set noon",
        "flowstyle smooth",
        "flowstyle quality high",
        "flowstyle drift 100",
        "fill -16 172 -20 15 179 19 stone",
        "fill -16 180 -20 15 189 19 air",
        "fill -8 176 -8 8 176 8 sand",
        "fill -8 177 -8 8 179 8 water",
        "flow shore -16 180 -20",
        "flow tide false",
        "flow waves 0",
        "flow shoreeffect rain false",
        "flow shoreeffect evaporation false",
        "tp @s 0.5 180.7 4.25",
    ):
        c.command(cmd)
    c.call("look-at", 0, 180, 0)
    c.call("wait", 50)
    before = report["before"] = status(c)
    report["bare"] = marks(c)
    require(before["stored"] == 17 * 17 * 3 * 4096, "pool volume")
    require(report["bare"]["drift"] == 0, "unexpected activity above a deep bare pool")
    c.call("screenshot", folder / "bare.png")
    for line in (
        "fill -7 183 -6 0 183 2 cherry_leaves[persistent=true]",
        "fill 1 183 -6 6 183 2 oak_leaves[persistent=true]",
    ):
        c.command(line)
    steps = report["canopy"] = []
    for _ in range(10):
        c.call("wait", 15)
        steps.append(marks(c))
    require(0 < steps[-1]["drift"] <= 26, "no drift below leaves or budget exceeded")
    c.call("screenshot", folder / "canopy.png")
    c.command("flow splash 0 179 0")
    c.call("wait", 9)
    report["impact"] = marks(c)
    c.call("screenshot", folder / "impact.png")
    c.command("flowstyle drift 0")
    c.call("wait", 8)
    report["off"] = marks(c)
    require(report["off"]["drift"] == report["off"]["rings"] == 0, "surviving drift")
    c.call("screenshot", folder / "off.png")
    c.command("flowstyle drift 10")
    c.call("wait", 40)
    report["reduced"] = marks(c)
    require(0 < report["reduced"]["drift"] <= 3, "density override failed")
    c.command("flowstyle quality potato")
    c.call("wait", 12)
    report["potato"] = marks(c)
    require(report["potato"]["drift"] == 0, "potato still gathering canopy data")
    after = report["after"] = status(c)
    require(before["stored"] == after["stored"] and before["edits"] == after["edits"],
            "client density or canopy changed the water balance")
    report["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--disposable", action="store_true", required=True)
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
