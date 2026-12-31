"""Measure a matched item drop and underwater TNT in an isolated test world."""
import argparse
import json
from pathlib import Path
import re

from flow_basin import Client, require, volume

BOX = (-5, 180, -5, 5, 190, 5)
TOTAL = 11 * 11 * 7 * 8


def pool(c):
    c.command("flow disable")
    c.command("flow auto false")
    c.command("fill -6 179 -6 6 190 6 bedrock")
    c.command("fill -5 180 -5 5 190 5 air")
    c.command("flow region -5 180 -5 5 190 5")
    c.command("fill -5 180 -5 5 186 5 water")
    c.call("wait", 20)
    require(c.status()["units"] == TOTAL, "bad initial pool")


def items(c, on):
    c.command("kill @e[type=item,distance=..20]")
    for option in ("float", "sink"):
        c.command(f"flow effect {option} {on}")
    for x, item in [(-2.5, "feather"), (2.5, "iron_ingot")]:
        c.command(f'summon minecraft:item {x} 183.5 0.5 '
                  f'{{Item:{{id:"minecraft:{item}",count:1}},PickupDelay:200s}}')
    c.call("wait", 24)
    positions = {}
    for x, name in ((-2.5, "Feather"), (2.5, "Iron Ingot")):
        selector = f"@e[type=item,x={x},y=183,z=0.5,sort=nearest,limit=1]"
        reply = c.command(f"data get entity {selector} Pos")["chat"][0]
        require(reply.startswith(name + " "), f"wrong item response {reply}")
        pos = [float(n) for n in re.findall(r"(-?[0-9.]+)d", reply)]
        require(len(pos) == 3 and pos[0] == x, "unexpected item position")
        positions[name] = pos
    c.command("kill @e[type=item,distance=..20]")
    return positions


def blast(c, on):
    c.command(f"flow effect surge {on}")
    require(c.status()["units"] == TOTAL, "initial volume")
    c.command("summon minecraft:tnt 0.5 186 0.5 {fuse:8}")
    fuse = c.command("data get entity @e[type=tnt,limit=1] fuse")["chat"][0]
    require("Primed TNT" in fuse, "no TNT")
    samples = []
    for _ in range(24):
        c.call("wait", 2)
        wet = volume(c.blocks(BOX))
        require(sum(wet.values()) == TOTAL, "volume changed")
        samples.append(sum(v for (_, y, _), v in wet.items() if y > 186))
    require(c.status()["units"] == TOTAL, "server volume changed")
    return samples


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--disposable", action="store_true", required=True,
                   help="overwrites test site, clears nearby drops and explodes TNT")
    args = p.parse_args()
    c = Client(args.ctl, args.socket)
    require(c.call("state")["gamemode"] in ("creative", "spectator"), "creative world only")
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 190 5.5")
    c.call("wait", 14)
    c.call("wait-for", "loaded", "--timeout", 45)
    require(c.call("state")["player"]["block_pos"] == [0, 190, 5], "bad teleport")
    out = {"units": TOTAL}
    with args.out.open("x", encoding="utf-8") as log:
        for mode in ("false", "true"):
            pool(c)
            out[mode] = dict(positions=items(c, mode), above_surface=blast(c, mode))
        print(json.dumps(out, indent=2), file=log)
        print(out)
    ref, active = out["false"], out["true"]
    require(not max(ref["above_surface"]) and max(active["above_surface"]) > 0, "no surge")
    require(active["positions"]["Feather"][1] > ref["positions"]["Feather"][1]
            and active["positions"]["Iron Ingot"][1] < ref["positions"]["Iron Ingot"][1],
            "density difference absent")


if __name__ == "__main__":
    main()
