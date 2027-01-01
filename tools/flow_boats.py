"""Two observers, a chest boat, a measured broadside wave and recovery.

Use --boats with flow_loopback.py and a disposable packaged Cove. This
test requires a dedicated server and two local operators.
"""

import json
import math
import re
import shutil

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
    try:
        return parse(feedback(c, "hull 0 63 11", "Flow hull"))
    except RuntimeError as exc:
        if "No hull within" not in str(exc):
            raise
        x, y, z = (math.floor(v) for v in motion(c)["Pos"])
        return parse(feedback(c, f"hull {x} {y} {z}", "Flow hull"))


def observer(c, command, key):
    marker = c.call("events", "--limit", 1)["last"]
    c.command(command)
    c.call("wait-for", "chat", key, "--since", marker, "--timeout", 8)
    for e in c.call("events", "--since", marker)["events"]:
        if e["event"] == "chat" and key in e["text"]:
            return parse(e["text"])
    raise RuntimeError(f"missing {command} reply")


def view(c):
    v = observer(c, "flowboats", "Flow boats frames=")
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


def motion(c, fields=("Pos", "Motion", "Rotation")):
    row = {}
    for field in fields:
        marker = c.call("events", "--limit", 1)["last"]
        c.command(f"data get entity {BOAT} {field}")
        c.call("wait", 4)
        for event in c.call("events", "--since", marker)["events"]:
            text = event.get("text", "")
            if event["event"] == "chat" and "entity data" in text:
                row[field] = [float(v) for v in re.findall(
                    r"-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?", text.split("[")[-1])]
    return row


def dam_pose(c):
    """Read the server's boat. Client blocks and pictures are separate measurements."""
    at = motion(c, ("Pos", "Rotation"))
    require(
        len(at.get("Pos", ())) == 3
        and len(at.get("Rotation", ())) == 2
        and all(math.isfinite(v) for values in at.values() for v in values),
        f"missing dam boat or incomplete pose {at}",
    )
    return at


def observe_dam(c, g, folder, snapshots):
    """Return a gate observer that keeps using the two real operators."""

    def record(step):
        if step == 0:
            for client, x, y, z in ((c, -91.5, 70.4, 24.5), (g, -95.0, 70.3, 11.5)):
                client.command(f"tp @s {x} {y} {z}")
                client.call("wait", 8)
                client.call("look-at", -97.4, 67.0, 18.2)
            c.command("summon minecraft:oak_chest_boat -96.5 66.1 18.5")
            c.call("wait", 24)
        at = dam_pose(c)
        snapshots.append(at)
        for client, name in ((c, "near"), (g, "far")):
            client.call("screenshot", folder / f"sluice-{step}-{name}.png")
        print("Gate boat", step, at, flush=True)

    return record


def dam_travel(poses):
    """Does the hull respond to the release, beyond resting contact on gravel?"""
    x = poses[0]["Pos"][0]
    yaw = poses[0]["Rotation"][0]
    return {
        "downstream_blocks": max(p["Pos"][0] - x for p in poses),
        "heading_change_degrees": max(
            abs((p["Rotation"][0] - yaw + 180) % 360 - 180) for p in poses
        ),
    }


def broadside(entity):
    """Aim the same radius-two pulse across both supports on one rail.

    A mounted boat can travel several blocks while its client reconciles
    motion, even with external currents off. Use the actual horizontal
    position and yaw when the water clock stops. Match vessel::stations.
    """
    x, _, z = entity["Pos"]
    yaw = math.radians(entity["Rotation"][0])
    fx, fz = -math.sin(yaw), math.cos(yaw)

    def stations(side):
        return [
            (math.floor(x + a * .79 * fx - side * .54 * fz),
             math.floor(z + a * .79 * fz + side * .54 * fx))
            for a in (-1, 1)
        ]

    wet, dry = stations(1), stations(-1)
    choices = []
    for u in range(math.floor(x) - 3, math.floor(x) + 4):
        for v in range(math.floor(z) - 3, math.floor(z) + 4):
            def hit(q, u=u, v=v):
                return (q[0] - u) ** 2 + (q[1] - v) ** 2 <= 4

            if all(map(hit, wet)):
                distance = (u + .5 - x + 2 * fz) ** 2 + (v + .5 - z - 2 * fx) ** 2
                offset = abs(u - math.floor(x)) + abs(v - math.floor(z))
                choices.append((sum(map(hit, dry)), distance, offset, u, v))
    overlap, _, _, u, v = min(choices)
    if not overlap:
        return [(u, v, 2)]

    # At some sub-block offsets a disk covering both near stations
    # necessarily touches the far rail with its tip. Move only those
    # cells to the nearest free positions behind the crest. The paused
    # water still receives exactly thirteen full columns in one tick.
    disk = {
        (u + a, v + b) for a in range(-2, 3) for b in range(-2, 3)
        if a * a + b * b <= 4
    } - set(dry)
    behind = sorted(
        (a * a + b * b, -a * fz + b * fx, u + a, v + b)
        for a in range(-3, 4) for b in range(-3, 4)
        if -a * fz + b * fx > 0 and (u + a, v + b) not in disk | set(dry)
    )
    disk.update((a, b) for _, _, a, b in behind[:13 - len(disk)])
    require(len(disk) == 13 and set(wet) <= disk, f"rails share a column at {entity}")
    return [(a, b, 0) for a, b in sorted(disk)]


def wave(c, gap):
    # Keep the charge and server cadence fixed. On a mounted boat the
    # client can still correct its position between water steps. Sample
    # the entity on the server before each pulse and hit the same rail.
    c.command("tick freeze")
    c.call("wait", 5)
    ticks = []
    try:
        start = status(c)
        c.call("wait", 12)
        berth = motion(c)
        pulse = broadside(berth)
        idle = status(c)
        require(idle["step"] == start["step"], f"water advanced under /tick freeze: {start['step']} to {idle['step']}")
        charges = []
        for n in range(4):
            target = berth if n == 0 else motion(c)
            brush = pulse if n == 0 else broadside(target)
            for u, v, radius in brush:
                feedback(c, f"brush {u} 63 {v} {radius} add 4096", "Updated add")
            c.command(f"tick step {gap}")
            c.call("wait", gap + 6)
            ticks.append(status(c))
            charges.append({"berth": target, "pulse": brush, "trim": hull(c),
                            "edits": ticks[-1]["edits"] - start["edits"]})
            require(charges[-1]["edits"] == (n + 1) * 13 * 4096,
                    "a wave missed the wet cells at the hull")
        observed = [r["step"] - start["step"] for r in ticks]
        require(
            observed == [gap * n for n in range(1, 5)],
            f"requested {gap} water steps per push, saw {observed}",
        )
        added = ticks[-1]["edits"] - start["edits"]
        require(added == 4 * 13 * 4096, "water brush missed part of the pool")
        result = {"gap": gap, "idle_steps": idle["step"] - start["step"],
                  "steps": observed, "added": added, "after": hull(c), "berth": berth, "pulse": pulse, "charges": charges}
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


def follow(g, folder, name):
    """Keep the spectator's eye on the moving hull even if it is submerged."""
    target = motion(g)
    x, y, z = target["Pos"]
    g.command(f"tp @s {x + 2.25} {y - .53} {z + 2.4}")
    g.call("wait", 8)
    g.call("look-at", x, y + .29, z)
    g.call("wait", 6)
    g.call("screenshot", folder / (name + ".png"))
    return target


def click_hull(c, g, out, folder, name):
    # The stock crosshair query only reports mobs and blocks. Sample the
    # boat on the server. Wait until it has reached the surface before
    # approaching, then aim again immediately before dispatching input.
    trial = out[name] = {"approach": []}
    for _ in range(10):
        at = motion(g, ("Pos", "Motion"))
        trial["approach"].append(at)
        x, y, z = at["Pos"]
        if y >= 62.25 and abs(at["Motion"][1]) < 0.055:
            break
        c.call("wait", 10)
    else:
        raise RuntimeError("the hull did not settle near the surface")
    c.command(f"tp @s {x} {y + 0.05} {z + 1.75}")
    c.call("wait", 15)
    c.call("look-at", x, y + 0.30, z)
    trial["held"] = c.call("inventory")["held"]
    trial["view"] = view(c)
    c.call("screenshot", folder / f"{name}-approach.png")
    state = c.call("state")
    eye = state["player"]["eye"]
    trial["berth"] = motion(g, ("Pos",))
    x, y, z = trial["berth"]["Pos"]
    trial.update(
        eye=eye,
        distance=math.dist(eye, [x, y + 0.30, z]),
        screen=state["screen"],
        swings=state["swings"],
    )
    require(trial["distance"] < 3.1 and not trial["held"], f"reach or hand {trial}")
    c.call("look-at", x, y + 0.30, z)
    c.call("use-item")
    c.call("wait", 8)
    after = c.call("state")
    trial["after"] = {
        "swings": after["swings"],
        "screen": after["screen"],
        "view": view(c),
        "response": hull(g),
    }
    c.call("screenshot", folder / f"{name}-click.png")


def rescue(c, g, out, folder):
    c.command("item replace entity @s weapon.mainhand with air")
    click_hull(c, g, out, folder, "attempt")
    c.call("wait", 77)
    up = out["righted"] = hull(g)
    out["after_attempt"] = follow(g, folder, "after-attempt")
    require(
        not up["inverted"] and not up["recovery"] and abs(up["roll"]) < 34,
        "hull not recovered with an empty hand",
    )


def board(c, g, out, folder):
    click_hull(c, g, out, folder, "boarding")
    c.call("wait", 12)
    out["boarded"] = hull(g)
    require(out["boarded"]["riders"] == 1, "recovered hull refused the passenger")
    out["berth_restored"] = follow(g, folder, "righted")
    c.call("wait", 50)
    position = out["seated_position"] = follow(g, folder, "seated")["Pos"]
    out["seated"] = hull(g)
    # The spectator has the boat and its seat in frame. Check the submitted
    # water geometry separately from the server's unmodified gauge.
    out["hull_cells"] = observer(g, "flowstyle status", "hull_cells=")["hull_cells"]
    x, _, z = map(math.floor, position)
    out["waterline"] = feedback(g, f"sample {x} 63 {z}", "Flow gauge")
    require(out["seated"]["riders"] == 1, "passenger lost after boarding")
    require(out["hull_cells"], "the water surface did not follow the visible hull")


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
    out["berth_after_wave"] = follow(g, folder, "post-wave")
    require(
        inverted["inverted"]
        and abs(inverted["roll"]) >= 165
        and inverted["riders"] == 0,
        "the same charge sent rapidly did not overturn and unload the boat",
    )
    x, y, z = motion(g)["Pos"]
    c.command(f"tp @s {x} {y + .55} {z + 2}")
    c.call("look-at", x, y + .24, z)
    out["berth_inverted"] = follow(g, folder, "inverted")
    both = out["inverted_views"] = [view(c), view(g)]
    require(
        all(abs(v["roll"]) >= 165 and not v["boarding"] for v in both),
        "observers disagree on hull orientation",
    )
    c.command(f"ride @s mount {BOAT}")
    c.call("wait", 10)
    require(hull(g)["riders"] == 0, "inverted hull accepted a passenger")
    rescue(c, g, out, folder)
    board(c, g, out, folder)
    out["final"] = status(g)
    require(
        out["final"]["stored"] == out["disk"]["stored"] + out["fast"]["added"],
        "second impulse has unaccounted water",
    )


def resume(args, report, instance, connected):
    """Finish the two click checks from a stopped local --boats trial."""
    old = args.resume_capsize
    original = old / "session/world"
    previous = json.loads((old / "results.json").read_bytes())
    require(
        previous["horizon"] == report["horizon"]
        and previous["mod_source"] == report["mod_source"]
        and previous["overturned"]["inverted"]
        and original.resolve() not in args.output.parents,
        "need a stopped capsize on this build and a separate output",
    )
    total = previous["disk"]["stored"] + previous["fast"]["added"]
    directory = args.output / "session/world"
    shutil.copytree(original, directory)
    report["world_sha256"] = previous["world_sha256"]
    report["start"] = read((directory / "horizon-mod-data/flow/shore.bin").read_bytes())
    require(report["start"]["stored"] == total, "saved balance after capsize")
    with instance(args, "reopen", "server"), connected(args, "clicks") as (c, g):
        watch(g)
        c.command("gamemode creative @s")
        c.command("tp @s 0.5 64 13")
        c.call("wait", 45)
        report["before"] = hull(g)
        report["berth_inverted"] = follow(g, args.output, "inverted")
        # The model is requested only when the boat enters a client's
        # frustum. A reopened save has no common starting camera.
        x, y, z = report["berth_inverted"]["Pos"]
        c.call("look-at", x, y + 0.30, z)
        c.call("wait", 18)
        report["inverted_views"] = [view(c), view(g)]
        require(
            report["before"]["inverted"]
            and all(
                abs(v["roll"]) >= 165 and not v["boarding"]
                for v in report["inverted_views"]
            ),
            "overturned boat did not survive the restart",
        )
        rescue(c, g, report, args.output)
        board(c, g, report, args.output)
        require(report["boarded"]["cargo"] == previous["cargo"]["cargo"], "lost cargo")
        report["final"] = status(g)
        require(
            report["final"]["stored"] == total, "recovery changed the water balance"
        )


def exercise(args, report, instance, connected):
    if args.resume_capsize:
        return resume(args, report, instance, connected)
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
