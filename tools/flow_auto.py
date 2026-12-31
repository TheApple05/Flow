"""Verify a finite cross-chunk drop on an isolated Horizon creative save."""
import argparse
import json
from pathlib import Path

from flow_basin import Client, require, volume


def check(c):
    require(c.call("state")["gamemode"] in ("creative", "spectator"), "use creative mode")
    c.command("gamemode spectator @s")
    c.command("tp @s 16 247 7")
    c.call("wait", 12)
    c.call("wait-for", "loaded", "--timeout", 30)
    require(c.call("state")["player"]["block_pos"] == [16, 247, 7], "teleport failed")
    c.command("flow disable")
    c.command("fill 11 230 -1 18 255 1 bedrock")
    c.command("fill 12 250 0 14 251 0 air")
    c.command("fill 16 231 0 16 250 0 air")
    c.command("fill 16 231 0 17 231 0 air")
    c.command("flow auto true")
    c.command("fill 12 250 0 14 250 0 water")
    box = (12, 231, 0, 17, 251, 0)
    c.call("wait", 30)
    wet = volume(c.blocks(box))
    require(sum(wet.values()) == 24 and max(p[0] for p in wet) == 14, "closed rim leaked")
    c.command("setblock 15 250 0 air")
    trace = []
    for _ in range(20):
        c.call("wait", 12)
        wet = volume(c.blocks(box))
        trace.append([sum(wet.values()), sum(n for p, n in wet.items() if p[1] == 231)])
        require(trace[-1][0] == 24, f"gain or loss {trace}")
        if trace[-1][1] > 0:
            break
    require(trace[-1][1] > 0, f"water never crossed the chunk edge and drop {trace}")
    c.command("flow disable")
    c.call("wait", 5)
    return dict(ok=True, columns=["total", "floor"], samples=trace)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--disposable", action="store_true", required=True,
                   help="overwrites (11,230,-1)..(18,255,1) and enables automatic physics")
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    c = Client(args.ctl, args.socket)
    with args.out.open("x", encoding="utf-8") as f:
        try:
            result = check(c)
            print(json.dumps(result), file=f)
            print(result)
        finally:
            c.command("flow auto false")


if __name__ == "__main__":
    main()
