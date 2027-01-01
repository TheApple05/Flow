"""Measure two lanes in a disposable empty creative Overworld on Flow.

Overwrites a 32 by 40 test pool at (-16,172,-20) and changes equipment, weather
and player mode. Walks through a shallow lane and swims the length of a deep
one using the client's own movement keys. Use a fresh profile and no other mods.
"""

import argparse
import json
import re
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


def resistance(c):
    marker = c.call("events", "--limit", 1)["last"]
    c.command("flowstyle status")
    c.call("wait-for", "chat", "ballast=", "--since", marker, "--timeout", 8)
    for e in c.call("events", "--since", marker)["events"]:
        if e["event"] == "chat":
            pair = re.search(r"drag=(\d+) ballast=(\d+)", e["text"])
            if pair:
                return {"drag": int(pair[1]), "ballast": int(pair[2])}
    raise RuntimeError("client has no travel sample")


def measure(c, report):
    """Keep the pool and camera fixed and alternate the drag treatment."""
    rows = report["runs"] = []
    for drag in (True, False, False, True):
        c.command("gamemode spectator @s")
        c.command(f"flow shoreeffect drag {str(drag).lower()}")
        station(c, -5.5, 179.04, -1.5)
        c.command("gamemode survival @s")
        c.call("wait", 28)
        local = resistance(c)
        s = status(c)
        rows.append({"drag": drag, "resistance": local, "start": s, "track": []})
        require((local["drag"] > 0) == drag and local["ballast"] == 0, "unexpected client coefficients")
        path = rows[-1]["track"]

        def observe():
            player = c.call("state")["player"]
            path.append({key: player[key] for key in (
                "position", "block_pos", "velocity", "yaw", "pitch", "on_ground") if key in player})

        observe()
        with key(c, "w"):
            for _ in range(6):
                c.call("wait", 10)
                observe()
                if path[-1]["block_pos"][0] >= 1:
                    break
        end = rows[-1]["end"] = status(c)
        row = rows[-1]
        row["ticks"] = end["step"] - s["step"]
        row["pushes"] = end["pushes"] - s["pushes"]
        row["strides"] = end["strides"] - s["strides"]
        x = [float(p.get("position", p["block_pos"])[0]) for p in path]
        row["advance"] = round(x[-1] - x[0], 6)
        require(end["stored"] == report["start"]["stored"] and not end["error"],
                "lost water during walk")
        require(row["ticks"] > 0 and row["advance"] > 0, "no movement")
    speed = [row["advance"] / row["ticks"] for row in rows]
    report["relative_speed"] = ratio = (speed[0] + speed[3]) / (speed[1] + speed[2])
    require(0.6 < ratio < 1.1, "wading blocked or accelerated by passive resistance")
    report["measured"] = True


ARMOR = (
    ("feet", "boots"), ("legs", "leggings"), ("chest", "chestplate"), ("head", "helmet")
)


def prepare_lanes(c):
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


def pair(host, guest, report, *, reload=False):
    """Run on the dedicated test server with two separately rendered clients."""
    for c in (host, guest):
        c.command("gamemode spectator @s")
        station(c, 0.5, 192, 0.5)
        c.call("wait-for", "loaded", "--timeout", 60)
    if not reload:
        prepare_lanes(host)
        for slot, item in ARMOR:
            host.command(f"item replace entity @s armor.{slot} with iron_{item}")
    for cmd in ("gear true", "drag true", "trails true"):
        host.command("flow shoreeffect " + cmd)
    for c, z in ((host, 7.5), (guest, 10.5)):
        station(c, -5.5, 176.05, z)
        c.command("gamemode survival @s")
    host.call("wait", 16)
    mass = (11 + 18 * 4) * 7 * 4096
    samples = report["pairs"] = {}

    def observe(name, armored, bare):
        a, b = resistance(host), resistance(guest)
        state = status(guest)
        samples[name] = {"host": a, "guest": b, "step": state["step"], "stored": state["stored"]}
        require(state["stored"] == mass and state["error"] == 0, f"{name} changed water volume")
        require((a["drag"] > 0, a["ballast"] > 0) == armored, f"{name} host {a}")
        require((b["drag"] > 0, b["ballast"] > 0) == bare, f"{name} guest {b}")
        return state

    both, weight, plain, off = (True, True), (False, True), (True, False), (False, False)
    wet = observe("together", both, plain)
    require(samples["together"]["host"]["drag"] > samples["together"]["guest"]["drag"],
            "load did not change deep-water resistance")
    # Starting at y=176.05 puts both survival players on the stone bed.
    # Forward alone is a submerged walk. Check that separately, then
    # kick off and keep moving while clear of the bottom.
    with key(host, "w"), key(guest, "w"):
        report["host_walk"] = tick_until(host, -3)
        report["guest_walk"] = tick_until(guest, -3)
    floor = report["floor"] = status(host)
    require(floor["strides"] > wet["strides"], "missing submerged steps")
    with key(host, "w"), key(guest, "w"):
        with key(host, "space"), key(guest, "space"):
            host.call("wait", 15)
            report["kick"] = {
                "host": host.call("state")["player"]["block_pos"],
                "guest": guest.call("state")["player"]["block_pos"],
            }
        report["host_swim"] = tick_until(host, 1)
        report["guest_swim"] = tick_until(guest, 1)
    host.command("flow shoreeffect drag false")
    guest.call("wait", 10)
    moved = observe("just_weight", weight, off)
    report["moved"] = moved
    require(moved["strokes"] > floor["strokes"], "swimming left no strokes")
    host.command("flow shoreeffect drag true")
    host.command("flow shoreeffect gear false")
    guest.call("wait", 10)
    observe("just_drag", plain, plain)
    host.command("flow shoreeffect gear true")
    station(guest, -1.5, 180.05, 3.5)
    guest.call("wait", 17)
    observe("guest_dry", both, off)
    station(host, -3.5, 180.05, 3.5)
    host.call("wait", 36)
    # The two long teleports intentionally break contact. Any stored
    # coating goes back at its last position instead of crossing the map.
    skipped = report["teleport"] = observe("both_dry", off, off)
    require(skipped["coating"] == 0 and skipped["drips"] == moved["drips"],
            "teleport left a coating or carried a trail to a different lane")

    # Check an actual exit separately. Walk through the shallow lane,
    # climb the one-block lip and let the observer count the drips.
    station(host, -5.5, 179.04, -1.5)
    host.call("wait", 18)
    wading = report["wading"] = status(guest)
    require(wading["coating"] > 0 and wading["stored"] == mass, "dry wader")
    with key(host, "w"):
        report["approach"] = tick_until(host, 1)
        with key(host, "space"):
            report["exit"] = tick_until(host, 2)
        report["bank"] = tick_until(host, 6)
    host.call("wait", 72)
    dry = report["dry"] = observe("bank", off, off)
    require(dry["coating"] == 0 and dry["drips"] > wading["drips"],
            "carried water failed to drain on the bank")
    require(dry["strides"] > wading["strides"] and dry["prints"] > wading["prints"],
            "no connected wet walk and footprint")
    report["ok"] = True


def run(c, r, compare=False):
    require(c.call("state")["gamemode"] == "creative", "requires a fresh world")
    prepare_lanes(c)
    start = r["start"] = status(c)
    require(start["stored"] == (11 + 18 * 4) * 7 * 4096, "unexpected initial water")
    require(start["coating"] == 0, "body already wet")
    if compare:
        return measure(c, r)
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
    r["on_land"] = resistance(c)
    require(not any(r["on_land"].values()), "resistance followed the player onto dry land")
    station(c, -5.5, 177.8, 9.5)
    bare = r["bare"] = status(c)
    for slot, item in ARMOR:
        c.command(f"item replace entity @s armor.{slot} with iron_{item}")
    c.command("flow shoreeffect gear true")
    c.call("wait", 12)
    steel = r["iron"] = status(c)
    require(steel["coating"] > bare["coating"], "wet equipment made no difference")
    r["equipped"] = resistance(c)
    require(r["equipped"]["ballast"] > 0, "no additional downward force from equipment")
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
    p.add_argument("--measure", action="store_true", help="trace four forward walks with and without drag")
    args = p.parse_args()
    c = Client(args.ctl, args.socket)
    with args.out.open("x", encoding="utf8") as f:
        report = {}
        try:
            run(c, report, args.measure)
        finally:
            print(json.dumps(report, indent=2), file=f)
            c.command("gamemode spectator @s")


if __name__ == "__main__":
    main()
