"""Two observers, a chest boat, a measured broadside wave and recovery.

Use --boats with flow_loopback.py and a disposable packaged Cove. This
test requires a dedicated server and two local operators.
"""

import re

from flow_basin import require
from flow_cove_run import status
from flow_cove_server import install
from flow_review import feedback
from flow_water_check import read

BOAT = "@e[type=oak_chest_boat,limit=1]"


def parse(line):
    return {
        k: int(v) if v not in ("true", "false") else v == "true"
        for k, v in re.findall(r"(\w+)=(true|false|-?\d+)", line)
    }


def hull(c):
    return parse(feedback(c, "hull 0 63 11", "Flow hull"))


def view(c):
    row = c.command("flowboats").get("chat", [])
    line = next((s for s in row if "Flow boats frames=" in s), "")
    v = parse(line)
    require(
        v.get("frames", 0) > 0 and v.get("loaded", 0) > 0 and v.get("active") == 1,
        f"missing observer model {v}",
    )
    return v


def watch(g):
    g.command("gamemode spectator @s")
    g.command("tp @s 3.5 64 15")
    g.call("wait-for", "loaded", "--timeout", 48)
    g.call("look-at", 0.5, 63.2, 11)
    g.call("wait", 22)
    g.call("key", "f1", "tap")


def photo(g, folder, label):
    g.call("look-at", 0.5, 63.2, 11)
    g.call("wait", 7)
    g.call("screenshot", folder / (label + ".png"))


def motion(c):
    row = {}
    for field in ("Pos", "Motion", "Rotation"):
        marker = c.call("events", "--limit", 1)["last"]
        c.command(f"data get entity {BOAT} {field}")
        c.call("wait", 4)
        for event in c.call("events", "--since", marker)["events"]:
            text = event.get("text", "")
            if event["event"] == "chat" and "entity data" in text:
                row[field] = [float(v) for v in re.findall(
                    r"-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?", text.split("[")[-1])]
    return row


def wave(c, gap):
    # Each stroke adds 13 blocks of water at the same cells, west of
    # the boat. Server ticks determine spacing independently of client FPS.
    c.command("tick freeze")
    c.call("wait", 5)
    ticks = []
    try:
        start = status(c)
        berth = motion(c)
        c.call("wait", 12)
        idle = status(c)
        require(idle["step"] == start["step"], f"water advanced under /tick freeze: {start['step']} to {idle['step']}")
        for _ in range(4):
            feedback(c, "brush -2 63 11 2 add 4096", "Updated add")
            c.command(f"tick step {gap}")
            c.call("wait", gap + 6)
            ticks.append(status(c))
        observed = [r["step"] - start["step"] for r in ticks]
        require(
            observed == [gap * n for n in range(1, 5)],
            f"requested {gap} water steps per push, saw {observed}",
        )
        added = ticks[-1]["edits"] - start["edits"]
        require(added == 4 * 13 * 4096, "water brush missed part of the pool")
        result = {"gap": gap, "idle_steps": idle["step"] - start["step"],
                  "steps": observed, "added": added, "after": hull(c), "berth": berth}
        if gap == 1:
            trace = result["trace"] = []
            for tick in range(0, 21, 2):
                if tick:
                    c.command("tick step 2")
                    c.call("wait", 8)
                try:
                    trim = hull(c)
                except RuntimeError as exc:
                    if "No hull within" not in str(exc):
                        raise
                    trim = None
                row = {"step": status(c)["step"] - ticks[-1]["step"], "trim": trim}
                require(row["step"] == tick, "missed wave sample")
                if tick % 4 == 0:
                    row["entity"] = motion(c)
                trace.append(row)
        return result
    finally:
        c.command("tick unfreeze")


def load(c, g, out, folder):
    watch(g)
    c.command("gamemode creative @s")
    c.command("tp @s 0.5 65 13")
    c.call("wait-for", "loaded", "--timeout", 48)
    c.command("weather clear 12000")
    c.command("time set noon")
    for action in (
        "waves 0",
        "tide false",
        "dryfall",
        "shoreeffect rain false",
        "shoreeffect evaporation false",
        "shoreeffect currents false",
        "shoreeffect rocking true",
        "shoreeffect flooding true",
        "shoreeffect sinking false",
        "shoreeffect capsize false",
    ):
        c.command("flow " + action)
        c.call("wait", 3)
    c.call("wait", 110)
    out["start"] = status(c)
    c.command("summon minecraft:oak_chest_boat 0.5 63.15 11")
    c.call("wait", 36)
    c.call("look-at", 0.5, 63.2, 11)
    c.call("wait", 20)
    empty = out["empty"] = hull(c)
    out["onshore"] = [view(c), view(g)]
    for i in range(4):
        c.command(
            f"item replace entity {BOAT} container.{i} with minecraft:iron_block 64"
        )
    c.call("wait", 32)
    cargo = out["cargo"] = hull(g)
    require(
        cargo["cargo"] > empty["cargo"] and cargo["draft_mm"] > empty["draft_mm"],
        "chest mass did not change the draft",
    )
    c.command(f"ride @s mount {BOAT}")
    c.call("wait", 18)
    crew = out["crew"] = hull(c)
    require(
        crew["riders"] == 1 and crew["draft_mm"] > cargo["draft_mm"],
        "boarding did not load the hull",
    )
    out["slow"] = wave(g, 6)
    g.call("wait", 32)
    flooded = out["flooded"] = hull(c)
    require(flooded["water"] > 0 and not flooded["inverted"], "missing ballast")
    photo(g, folder, "flooded")
    out["end"] = status(g)
    require(
        out["end"]["stored"] - out["start"]["stored"] == out["slow"]["added"],
        "water storage does not include the charge to the wave",
    )


def recovery(c, g, out, folder):
    watch(g)
    c.command("gamemode creative @s")
    c.command("tp @s 0.5 65 13")
    c.call("wait", 35)
    after = out["reload"] = hull(g)
    require(
        after["water"] > 0 and after["cargo"] == out["cargo"]["cargo"],
        "lost cargo or floodwater on reload",
    )
    c.command("flow shoreeffect flooding false")
    c.call("wait", 18)
    b = out["bailed"] = hull(c)
    require(b["water"] == 0, "water still aboard")
    require(status(c)["stored"] == out["disk"]["stored"], "bailing changed the balance")
    # Reproduce the observed resting berth by the bottom step. First
    # verify the unoccupied boat can resurface without a passenger, a
    # teleport to the surface or an empty-hand interaction.
    c.command(f"tp {BOAT} 1.94 60 10.71 0 0")
    sunk = out["floor"] = motion(g)
    require(sunk["Pos"][1] < 61, f"missed the submerged fixture {sunk}")
    c.call("wait", 142)
    afloat = out["afloat"] = motion(g)
    photo(g, folder, "afloat")
    require(afloat["Pos"][1] > 62.0, f"submerged hull stayed down {afloat}")
    require(status(c)["stored"] == out["disk"]["stored"], "resurfacing changed the balance")

    # Position the recovered hull for the same brush as the first load.
    c.command(f"tp {BOAT} 0.5 62.85 11 0 0")
    c.call("wait", 7)
    out["before_boarding"] = motion(g)
    c.command(f"ride @s mount {BOAT}")
    c.command("flow shoreeffect capsize true")
    c.call("wait", 14)
    require(hull(g)["riders"] == 1, "passenger missing before impulse")
    out["fast"] = wave(g, 1)
    c.call("wait", 52)
    inverted = out["overturned"] = hull(g)
    photo(g, folder, "post-wave")
    require(
        inverted["inverted"]
        and abs(inverted["roll"]) >= 165
        and inverted["riders"] == 0,
        "the same charge sent rapidly did not overturn and unload the boat",
    )
    c.command("tp @s 0.5 63.3 13")
    c.call("look-at", 0.5, 63.2, 11)
    photo(g, folder, "inverted")
    both = out["inverted_views"] = [view(c), view(g)]
    require(
        all(abs(v["roll"]) >= 165 and not v["boarding"] for v in both),
        "observers disagree on hull orientation",
    )
    c.command(f"ride @s mount {BOAT}")
    c.call("wait", 10)
    require(hull(g)["riders"] == 0, "inverted hull accepted a passenger")
    c.command("item replace entity @s weapon.mainhand with air")
    c.call("look-at", 0.5, 63.2, 11)
    c.call("wait", 6)
    c.call("use-item")
    c.call("wait", 85)
    up = out["righted"] = hull(g)
    require(
        not up["inverted"] and not up["recovery"] and abs(up["roll"]) < 34,
        "hull not recovered with an empty hand",
    )
    c.command(f"ride @s mount {BOAT}")
    c.call("wait", 12)
    require(hull(g)["riders"] == 1, "recovered hull refused the passenger")
    photo(g, folder, "righted")
    out["final"] = status(g)
    require(
        out["final"]["stored"] == out["disk"]["stored"] + out["fast"]["added"],
        "second impulse has unaccounted water",
    )


def exercise(args, report, instance, connected):
    directory = args.output / "session/world"
    report["world_sha256"] = install(args.showcase, directory)
    with instance(args, "boats", "server"), connected(args, "load") as (c, g):
        load(c, g, report, args.output)
    report["disk"] = read((directory / "horizon-mod-data/flow/shore.bin").read_bytes())
    require(
        report["disk"]["aboard"] > 0 and report["disk"]["boats"] == 1,
        "the independent reader could not find water aboard",
    )
    with instance(args, "after", "server"), connected(args, "rescue") as (c, g):
        recovery(c, g, report, args.output)
