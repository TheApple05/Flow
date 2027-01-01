"""Measure two lanes in a disposable empty creative Overworld on Flow.

Overwrites a 32 by 40 test pool at (-16,172,-20) and changes equipment, weather
and player mode. Walks through a shallow lane and swims the length of a deep
one using the client's own movement keys. Use a fresh profile and no other mods.
"""

import argparse
import json
from contextlib import contextmanager
from pathlib import Path

from flow_basin import Client, require
from flow_cove_run import status


@contextmanager
def key(c, name):
    c.call("key", name, "down")
    try:
        yield
    finally:
        c.call("key", name, "up")


def station(c, x, y, z):
    c.command(f"tp @s {x} {y} {z} -90 0")
    c.call("wait", 6)


def tick_until(c, x):
    for _ in range(30):
        c.call("wait", 4)
        pos = c.call("state")["player"]["block_pos"]
        if pos[0] >= x:
            return pos
    raise RuntimeError(f"walk stopped at {pos}, wanted x >= {x}")


def run(c, r):
    require(c.call("state")["gamemode"] == "creative", "requires a fresh world")
    c.command("weather clear 900")
    c.command("time set noon")
    c.command("gamemode spectator @s")
    station(c, 0, 192, 0)
    c.call("wait-for", "loaded", "--timeout", 60)
    # Each lane has a dry border. The southern lane is four blocks deep.
    for cmd in (
        "fill -16 172 -20 15 179 19 stone",
        "fill -16 180 -20 15 189 19 air",
        "fill -9 179 -5 1 179 1 water",
        "fill -9 176 6 8 179 12 water",
        "flow shore -16 180 -20",
        "flow waves 0",
        "flow tide false",
        "flow shoreeffect rain false",
        "flow shoreeffect currents false",
        "flow shoreeffect drag true",
        "flow shoreeffect gear false",
        "flow shoreeffect trails true",
    ):
        c.command(cmd)
    c.call("wait", 38)
    start = r["start"] = status(c)
    require(start["stored"] == (11 + 18 * 4) * 7 * 4096, "unexpected initial water")
    require(start["coating"] == 0, "body already wet")
    station(c, -5.5, 179.04, -1.5)
    c.command("gamemode survival @s")
    c.call("wait", 18)
    wet = r["wading"] = status(c)
    require(wet["body_ml"] and wet["coating"], "no held water in the pool")
    c.call("wait", 14)
    require(status(c)["strides"] == wet["strides"], "idle walker left a trail")
    with key(c, "w"):
        r["approach"] = tick_until(c, 1)
        with key(c, "space"):
            r["exit"] = tick_until(c, 2)
        r["bank"] = tick_until(c, 6)
    c.call("wait", 57)
    dry = r["dry"] = status(c)
    require(dry["strides"] > wet["strides"], "no footsteps")
    require(dry["drips"] > wet["drips"], "no water shed off the body")
    require(dry["prints"] > wet["prints"], "no water carried onto dry stone")
    require(dry["coating"] == 0, "clothing did not drain")
    station(c, -5.5, 177.8, 9.5)
    bare = r["bare"] = status(c)
    for slot, item in (
        ("feet", "boots"), ("legs", "leggings"), ("chest", "chestplate"), ("head", "helmet")
    ):
        c.command(f"item replace entity @s armor.{slot} with iron_{item}")
    c.command("flow shoreeffect gear true")
    c.call("wait", 12)
    steel = r["iron"] = status(c)
    require(steel["coating"] > bare["coating"], "wet equipment made no difference")
    with key(c, "w"):
        r["dive"] = tick_until(c, -2)
    swim = r["swimming"] = status(c)
    require(swim["strokes"] > steel["strokes"], "no swimming pulses")
    c.command("flow shoreeffect trails false")
    c.call("wait", 10)
    off = r["disabled"] = status(c)
    require(off["coating"] == 0, "coat was stranded after switch")
    with key(c, "w"):
        tick_until(c, 1)
    final = r["final"] = status(c)
    require(final["strokes"] == off["strokes"], "trails continued after disabling")
    require(
        all(v["stored"] == start["stored"] and v["error"] == 0
            for v in (wet, dry, bare, steel, swim, off, final)),
        "closed lanes changed volume"
    )
    r["ok"] = True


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
            run(c, report)
        finally:
            print(json.dumps(report, indent=2), file=f)
            c.command("gamemode spectator @s")


if __name__ == "__main__":
    main()
