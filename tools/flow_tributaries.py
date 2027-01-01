"""Test two vanilla cascades sharing a valley on a disposable Overworld.

Overwrites (-13,217,-3)..(13,234,3) on the first run. Stop the game,
restart on the same world and use --resume to check the surviving feed.
Needs an operator. No game startup, quit, deletion or copying.
"""

import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require, volume
from flow_review import corners, feedback

VALLEY = (-13, 217, -3, 13, 234, 3)
PREVIEW = "preview " + corners(VALLEY)


def budget(start, end):
    delta = end["units"] + end["sealed"] - start["units"] - start["sealed"]
    expected = end["supplied"] - start["supplied"] - end["returned"] + start["returned"]
    require(delta == expected, f"expected {expected} eighths but stored {delta}")


def trace_routes(c, folder):
    """Switch sources, then revoke the overlay without touching the valley."""
    def local(command, fragment):
        since = c.call("events", "--limit", 1)["last"]
        c.command(command)
        c.call("wait-for", "chat", fragment, "--since", since, "--timeout", 8)
        return next(
            row["text"] for row in c.call("events", "--since", since)["events"]
            if row["event"] == "chat" and fragment in row["text"]
        )

    checks = {}
    c.command("tp @s 0.5 235 18.5 180 36")
    c.call("wait", 20)
    c.call("key", "f1", "tap")
    try:
        for index, head in enumerate(("[-12, 229, 0]", "[12, 226, 0]"), 1):
            detail = feedback(c, f"route {index}", "Flow route " + head)
            cells, shared = map(int, re.search(r"(\d+) cells, (\d+) shared", detail).groups())
            require(cells > shared > 0, detail)
            c.call("wait", 15)
            status = local("flowpath", "Flow path cells=")
            ready = re.search(r"cells=(\d+) lines=(\d+)/(\d+)", status)
            require(ready and tuple(map(int, ready.groups())) == (cells, cells + 3, cells + 3), status)
            c.call("screenshot", folder / f"route-{index}.png")
            checks[str(index)] = {"result": detail, "draw": status}
            if index == 1:
                checks["local_hide"] = local("flowpath hide", "Flow path hidden")
        feedback(c, "route 0", "Flow route hidden")
        c.call("wait", 10)
        checks["server_hide"] = local("flowpath", "Flow path hidden")
        c.call("screenshot", folder / "hidden.png")
        feedback(c, "route 3", "Outside")
    finally:
        c.call("key", "f1", "tap")
        c.command("tp @s 0 236 6")
        c.call("wait", 14)
    return checks


def run(c, log, resume=False, routes=None):
    require(c.call("state")["gamemode"] in ("spectator", "creative"), "isolated save only")
    c.command("gamemode spectator @s")
    c.command("tp @s 0 236 6")
    c.call("wait", 15)
    c.call("wait-for", "loaded", "--timeout", 45)
    require(c.call("state")["player"]["block_pos"] == [0, 236, 6], "not positioned")
    if resume:
        log["reopened"] = feedback(c, "feed 1", "[12, 226, 0]")
        require("2/8 maximum" in log["reopened"], "wrong discharge after restart")
        feedback(c, "feed 2", "Outside")
    else:
        for cmd in (
            "flow auto false",
            "weather clear",
            "fill " + corners(VALLEY) + " stone",
            "fill -12 229 0 -5 233 0 air",
            "fill 5 226 0 12 233 0 air",
            "fill -5 218 -2 5 233 2 air",
            "setblock -12 229 0 water",
            "setblock 12 226 0 water",
        ):
            c.command(cmd)
        c.call("wait", 270)
        original = c.blocks(VALLEY)
        require(all("level=8" in original[x, 222, 0] for x in (-5, 5)), "missing falls")
        require(original[0, 218, 0].startswith("water"), "tributaries never met")
        log["preview"] = feedback(c, PREVIEW, "possible feeds 2")
        require("• 1 body," in log["preview"], "expected a shared plunge pool")
        log["upper"] = feedback(c, "proposal 1", "[-12, 229, 0]")
        log["lower"] = feedback(c, "proposal 2", "[12, 226, 0]")
        feedback(c, "proposal 3", "Outside")
        if routes:
            log["routes"] = trace_routes(c, routes)
        feedback(c, "adopt balanced", "Several possible feeds")
        require(c.blocks(VALLEY) == original, "preview changed the valley")
        c.command("setblock 1 220 0 piston")
        if routes:
            log["stale_route"] = feedback(c, "route 1", "changed")
        log["stale"] = feedback(c, "adoptfeeds balanced", "changed")
        feedback(c, PREVIEW, "redstone")
        log["blocked"] = feedback(c, "adoptfeeds balanced", "without other warnings")
        c.command("setblock 1 220 0 air")
        feedback(c, PREVIEW, "possible feeds 2")
        feedback(c, "adoptfeeds balanced", "springs=2")
        c.call("wait", 24)
        log["two"] = c.status()
        feedback(c, "feed 2", "[12, 226, 0]")
        c.command("flow remove -12 229 0")
        c.call("wait", 12)
    first = log["one"] = c.status()
    require(first["springs"] == 1, "expected only the lower feed")
    c.call("wait", 100)
    last = log["continued"] = c.status()
    require(last["supplied"] > first["supplied"], "lower spring stopped")
    require(last["springs"] == 1, "receiving pool gained a spring")
    budget(first, last)
    if resume:
        c.command("flow remove 12 226 0")
        c.call("wait", 16)
        shut = log["shut"] = c.status()
        c.call("wait", 80)
        water = volume(c.blocks(VALLEY))
        finite = log["finite"] = c.status()
        require(not finite["springs"] and shut["supplied"] == finite["supplied"], "new supply")
        require(sum(water.values()) == finite["units"], "live block inventory differs")
        budget(last, shut)
        budget(shut, finite)
    else:
        budget(log["two"], first)
    log["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--disposable", action="store_true", required=True)
    p.add_argument("--resume", action="store_true")
    p.add_argument("--routes", action="store_true", help="verify and capture source overlays")
    args = p.parse_args()
    log = {}
    with args.out.open("x", encoding="utf-8") as out:
        try:
            run(Client(args.ctl, args.socket), log, args.resume, args.out.parent if args.routes else None)
        finally:
            print(json.dumps(log, indent=2), file=out)
    print("Restored and isolated the lower spring" if args.resume else "Two supplies verified")


if __name__ == "__main__":
    main()
