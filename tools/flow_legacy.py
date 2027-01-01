"""Keep a running legacy waterfall next to an automatically managed new tank.

Use an isolated creative world and save normally before restarting the game.
The setup overwrites (8,237,3)..(19,249,9). Resume tests both owners.
"""

import argparse
import json
from pathlib import Path

from flow_basin import Client, require, volume

STREAM = (9, 238, 4, 18, 246, 4)
TANK = (10, 240, 8, 17, 241, 8)


def water(c):
    return {p: b for p, b in c.blocks(STREAM).items() if b.split("[")[0] == "water"}


def full(c):
    wet = water(c)
    return (
        (9, 246, 4) in wet
        and (17, 238, 4) in wet
        and all((12, y, 4) in wet for y in range(238, 247))
    )


def wait(c, test, message):
    for _ in range(24):
        if test():
            return
        c.call("wait", 10)
    raise RuntimeError(message)


def ownership(c, x, y, z):
    text = c.command(f"flow owner {x} {y} {z}").get("chat", [])
    prefix = f"Water owner [{x}, {y}, {z}] "
    answer = next((s.removeprefix(prefix) for s in text if s.startswith(prefix)), None)
    require(answer, f"missing owner at {(x, y, z)}")
    return answer


def sample(c):
    wet = volume(c.blocks(TANK))
    require(sum(wet.values()) == 24, f"expected three finite blocks, saw {wet}")
    require(full(c), "old waterfall or channel dried out")
    require(
        ownership(c, 9, 246, 4) == ownership(c, 12, 240, 4) == "Horizon",
        "old source taken over",
    )
    require(
        all(ownership(c, *p) == "Flow finite water" for p in wet), "new tank not finite"
    )
    return {
        "stream_cells": len(water(c)),
        "finite_cells": len(wet),
        "units": sum(wet.values()),
        "downstream": sum(n for (x, _, _), n in wet.items() if x >= 14),
    }


def check(c, resume):
    require(c.call("state")["gamemode"] in ("creative", "spectator"), "use creative")
    c.command("gamemode spectator @s")
    c.command("tp @s 14 249 6")
    c.call("wait", 8)
    c.call("wait-for", "loaded", "--timeout", 45)
    if not resume:
        for cmd in (
            "flow auto false",
            "fill 8 237 3 19 249 9 bedrock",
            "fill 9 246 4 12 246 4 air",
            "fill 12 238 4 12 246 4 air",
            "fill 12 238 4 18 238 4 air",
            "setblock 9 246 4 water",
            "fill 10 240 8 12 241 8 air",
            "fill 14 240 8 17 241 8 air",
        ):
            c.command(cmd)
        wait(c, lambda: full(c), "legacy waterfall failed before conversion")
        c.command("flow auto true")
        c.command("flow wake 9 246 4")
        c.command("fill 10 240 8 12 240 8 water")
        c.call("wait", 60)
    closed = sample(c)
    require(closed["downstream"] == 0, "finite tank crossed a closed gate")
    if not resume:
        return {"phase": "setup", "closed": closed}
    c.command("setblock 13 240 8 air")
    wait(
        c,
        lambda: any(x >= 14 for x, y, z in volume(c.blocks(TANK))),
        "finite water slept after restart",
    )
    c.call("wait", 45)
    opened = sample(c)
    # Obstruct the old head, wait for normal drainage and then reopen it.
    # Flow must never repaint that old route or steal the returning trickle.
    c.command("setblock 10 246 4 bedrock")
    wait(c, lambda: len(water(c)) == 1, "old waterfall could not drain after closure")
    c.command("setblock 10 246 4 air")
    wait(c, lambda: full(c), "old feed did not recover")
    restored = sample(c)
    c.command("flow auto false")
    require(ownership(c, 10, 240, 8) == "Horizon", "control did not return to Horizon")
    return {
        "phase": "restart",
        "closed": closed,
        "opened": opened,
        "reopened": restored,
    }


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--disposable", action="store_true", required=True)
    p.add_argument("--resume", action="store_true")
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    with args.out.open("x", encoding="utf8") as output:
        result = check(Client(args.ctl, args.socket), args.resume)
        json.dump(result, output, indent=2)
        output.write("\n")
    print(result)


if __name__ == "__main__":
    main()
