"""Exercise a running, disposable Cascade Cove and independently check its water balance."""

import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require, volume
from flow_cove_sites import DAM, GATE, TANK


def shelf_volume(c, box):
    from flow_review import feedback

    row = feedback(c, "shelf " + " ".join(map(str, box)), "Flow shelf ")
    found = re.search(r"cells=(\d+) units=(\d+) fresh=(\d+)", row)
    require(found is not None, "missing shelf inventory")
    return dict(zip(("cells", "units", "fresh"), map(int, found.groups()), strict=True))


def status(c, *, travelling=False):
    since = c.call("events", "--limit", 1)["last"]
    lines = c.command("flow surf").get("chat", [])
    if not any("stored=" in row for row in lines):
        c.call("wait-for", "chat", "stored=", "--since", since, "--timeout", 8)
        lines = [
            ev["text"]
            for ev in c.call("events", "--since", since)["events"]
            if ev["event"] == "chat"
        ]
    line = next(row for row in lines if "stored=" in row)
    numbers = {k: int(v) for k, v in re.findall(r"\b(\w+)=(-?\d+)(?![\d.])", line)}
    hit = re.search(r"\bimpact=\[(-?\d+),\s*(-?\d+),\s*(-?\d+)\]", line)
    if hit:
        for axis, value in zip("xyz", hit.groups()):
            numbers[f"impact_{axis}_cm"] = int(value)
    distant = "Shore distant" in line
    require("Shore active" in line or (travelling and distant), line)
    if travelling:
        numbers["distant"] = distant
    balance = (
        sum(numbers[k] for k in ["start", "feed", "rain", "in", "edits"])
        - numbers["out"]
        - numbers["evap"]
    )
    require(balance == numbers["stored"] and numbers["error"] == 0, line)
    print(line, flush=True)
    return numbers


def discharge(a, b):
    """The generated spring must supply every wet step, even at capacity."""
    steps = b["step"] - a["step"]
    require(steps > 0, "stalled simulation")
    require(b["feed"] - a["feed"] == 885 * steps, "interrupted spring")
    require(b["air"] + b["shelves"] <= 1024, "water sample budget")
    return steps


def shelf(c, report, frames=None):
    """Reproduce the former cliff stall on a fresh or restored disposable Cove."""
    from flow_review import feedback
    from flow_take import settings

    def view(name, pos, point):
        c.command("tp @s " + " ".join(map(str, pos)))
        c.call("wait", 4)
        c.call("look-at", *point)
        c.call("wait", 10)
        if frames:
            c.call("screenshot", frames / (name + ".png"))

    def sample(key, ticks):
        c.call("wait", ticks)
        report[key] = row = status(c)
        report["supplied_steps"] += discharge(rows[-1], row)
        rows.append(row)
        return row

    box = (-5, 124, -10, 5, 125, -2)
    corners = " ".join(map(str, box))
    c.call("wait-for", "loaded", "--timeout", 60)
    c.command("gamemode spectator @s")
    c.command("time set noon")
    c.command("weather clear 12000")
    c.command("flowstyle smooth")
    c.command("flowstyle quality auto")
    c.command("flowstyle effect optics true")
    c.call("wait", 12)
    report["style"] = settings(c)
    require(report["style"] == ("smooth", "auto", True), "unexpected optics")
    require(not c.blocks(box), "test area was already occupied")
    if frames:
        frames.mkdir()
        c.call("key", "f1", "tap")
    report["arrival"] = status(c)
    rows = [report["arrival"]]
    report["supplied_steps"] = 0
    try:
        a = sample("open", 132)
        require(a["impacts"] > rows[0]["impacts"], "dry waterfall")
        view("approach", (2.8, 65.1, 10.9), (0, 68, -9.6))
        view("cliff", (8.5, 123.5, 0.5), (0, 125, -8))
        c.command(f"fill {corners} stone keep")
        b = sample("raised", 120)
        cells = c.blocks(box)
        require(len(cells) == 198 and set(cells.values()) == {"stone"}, "shelf shape")
        require(b["impact_y_cm"] - a["impact_y_cm"] > 5600, "missed raised shelf")
        report["gauge"] = feedback(c, "sample 0 126 -6", "Flow gauge")
        require("surface=126." in report["gauge"], "no elevated water")
        view("pool", (4.8, 126.2, -0.2), (0.5, 126.12, -6.5))
        c.command("flowstyle effect optics false")
        c.call("wait", 10)
        require(settings(c)[2] is False, "optics did not switch off")
        if frames:
            c.call("screenshot", frames / "geometry.png")
        c.command("flowstyle effect optics true")
        view("diverted", (8.5, 65, 18.5), (0.5, 67.5, -9.5))
        sample("overflow", 145)
        high = sample("sustained", 175)
        require(high["impacts"] > b["impacts"], "diverted water stopped")
        c.command(f"fill {corners} air replace stone")
        low = sample("released", 155)
        require(not c.blocks(box), "shelf was not removed")
        require(low["impact_y_cm"] < 600, "water did not reach the lower pool")
        view("restored", (2.8, 65.1, 10.9), (0, 68, -9.6))
        last = sample("running", 150)
        require(last["impacts"] > low["impacts"], "waterfall did not recover")
    finally:
        c.command("flowstyle effect optics true")
        if frames:
            c.call("key", "f1", "tap")


def ridge(c, report, frames=None):
    """Compare the normal, reduced and reentered stream on one disposable client."""
    c.call("wait-for", "loaded", "--timeout", 60)
    c.command("gamemode spectator @s")
    c.command("weather clear 12000")
    c.command("time set noon")
    c.command("flowstyle smooth")
    home = "tp @s 4.5 68 14"
    c.command(home)
    c.call("wait", 130)
    report["start"] = start = status(c)
    require(start["mapped"], "incomplete shore map")
    if frames:
        frames.mkdir()
        c.call("key", "f1", "tap")

    def check(key, target, position, look):
        # A long teleport can complete after an early look-at. In that case
        # the client kept the uphill angle from the pool and photographed sky.
        c.call("wait-for", "loaded", "--timeout", 60)
        observations = report[key] = []
        for _ in range(12):
            before = c.call("state")["player"]
            if before["block_pos"] != position:
                c.call("wait", 5)
                continue
            facing = c.call("look-at", *look)
            c.call("wait", 25)
            camera = c.call("state")["player"]
            turn = (camera["yaw"] - facing["yaw"] + 180) % 360 - 180
            if (camera["block_pos"] != position or abs(turn) > 0.1
                    or abs(camera["pitch"] - facing["pitch"]) > 0.1):
                continue
            marker = c.call("events", "--limit", 1)["last"]
            c.command("flowstyle status")
            c.call(
                "wait-for",
                "chat",
                "disabled effects",
                "--since",
                marker,
                "--timeout",
                8,
            )
            lines = [
                e["text"]
                for e in c.call("events", "--since", marker)["events"]
                if e["event"] == "chat" and "disabled effects" in e["text"]
            ]
            row = status(c, travelling=True)
            lod = c.call("status").get("lod", {})
            observations.append({
                "client": lines, "server": row,
                "camera": {k: camera[k] for k in ("eye", "yaw", "pitch")},
                "terrain": {k: lod.get(k) for k in (
                    "distance", "effective_distance", "terrain_distance", "source",
                    "active_tiles", "cached_tiles", "resident_quads", "refined_samples",
                )},
            })
            m = re.search(
                r"shore (local|ridge) step=(\d+) quads=(\d+)", " ".join(lines)
            )
            expected = "ridge" if key == "approach" and row["distant"] else target
            if (
                m
                and m[1] == expected
                and int(m[3]) > 0
                and abs(row["step"] - int(m[2])) <= 30
            ):
                if frames:
                    c.call("screenshot", frames / (key + ".png"))
                return row
        if frames:
            c.call("screenshot", frames / (key + "-unresolved.png"))
        raise AssertionError(
            f"no fresh {target} draw at {key}, inspect terrain coverage and LOD"
        )

    try:
        check("pool", "local", [4, 68, 14], [0, 102, -11])
        for name, z, stream in [
            ("approach", 236, "local"),
            ("edge", 259, "ridge"),
            ("high", 340, "ridge"),
        ]:
            c.command(f"tp @s 3.5 185 {z}")
            c.call("wait", 8)
            row = check(name, stream, [3, 185, z], [0, 114, -11])
            discharge(start, row)
        c.call("wait", 120)
        report["budget"] = last = status(c, travelling=True)
        ticks = discharge(row, last)
        updates = last["ridge_updates"] - row["ridge_updates"]
        delta = last["ridge_bytes"] - row["ridge_bytes"]
        require(0 < updates <= ticks // 10 + 1, "wrong observation rate")
        require(
            0 < delta < updates * 5600 and delta == last["bytes"] - row["bytes"],
            "unexpected packets on the distant connection",
        )
        c.command(home)
        c.call("wait", 35)
        back = check("return", "local", [4, 68, 14], [0, 102, -11])
        discharge(last, back)
    finally:
        c.command(home)
        if frames:
            c.call("key", "f1", "tap")


def advance(c, report, first, ticks, loaded):
    """Advance real server ticks in short batches. Keep every intermediate ledger."""
    require(0 <= ticks <= 72000, "expect up to three days of sprint ticks")
    frames = report["intervals"] = []
    left = ticks
    current = first
    while left > 0:
        count = min(left, 1200)
        since = c.call("events", "--limit", 1)["last"]
        c.command(f"tick sprint {count}")
        try:
            c.call("wait-for", "chat", "Sprint completed", "--since", since, "--timeout", 50)
        except RuntimeError:
            c.command("tick sprint stop")
            raise
        after = status(c, travelling=True)
        frames.append(after)
        steps = discharge(current, after)
        require(steps >= count, "the sprint covered fewer water steps than requested")
        require(after["distant"] != loaded, "observation changed during sprint")
        expected = 0 if loaded else steps
        require(after["remote_steps"] - current["remote_steps"] == expected, "wrong owner")
        if not loaded:
            require(all(after[k] == first[k] for k in ("writes", "bytes")), "remote output")
        current = after
        left -= count


def travel(c, report, ticks=0, loaded=False):
    """Run the same elevated waterfall nearby or after a verified unload."""
    c.call("wait-for", "loaded", "--timeout", 60)
    c.command("gamemode spectator @s")
    c.command("weather clear 12000")
    box = (-5, 124, -10, 5, 125, -2)
    corners = " ".join(map(str, box))
    home = "tp @s 2.8 65.1 10.9"
    c.command(home)
    c.call("wait", 45)
    require(not c.blocks(box), "occupied shelf volume")
    c.command(f"fill {corners} stone keep")
    c.call("wait", 145)
    report["start"] = before = status(c, travelling=True)
    require(before["mapped"] and before["perched"], "missing wet terrain record")
    try:
        report["travel"] = []
        if loaded:
            c.call("wait", 110)
            row = status(c, travelling=True)
            require(not row["distant"], "control unexpectedly unloaded")
            report["travel"].append(row)
        else:
            c.command("tp @s 1500.5 175 100.5")
            for _ in range(9):
                c.call("wait", 110)
                row = status(c, travelling=True)
                report["travel"].append(row)
                if row["distant"] and row["remote_steps"] > before["remote_steps"]:
                    break
            require(row["distant"], "the engine kept the patch loaded")
        advance(c, report, row, ticks, loaded)
        c.call("wait", 202)
        report["away"] = after = status(c, travelling=True)
        n = discharge(row, after)
        require(
            after["distant"] != loaded
            and after["remote_steps"] - row["remote_steps"] == (0 if loaded else n),
            "wrong water clock",
        )
        if not loaded:
            require(
                after["writes"] == row["writes"] and after["bytes"] == row["bytes"],
                "unloaded shore emitted blocks or packets",
            )
        require(
            after["impacts"] > row["impacts"] and after["perched"] > 0,
            "fall did not hit the shelf",
        )
    finally:
        c.command(home)
    c.call("wait", 95)
    report["back"] = back = status(c)
    discharge(before, back)
    require(
        back["remote_steps"] >= after["remote_steps"] and back["perched"],
        "water went missing on return",
    )
    require(len(c.blocks(box)) == 198, "shelf was overwritten on return")
    c.command(f"fill {corners} air replace stone")
    c.call("wait", 160)
    report["released"] = free = status(c)
    discharge(back, free)
    require(
        free["remote_steps"] == back["remote_steps"] and free["mapped"],
        "incomplete resurvey or repeated travel",
    )
    require(free["impact_y_cm"] < 600, "stale shelf")


def exercise(c, report):
    report["start"] = status(c)
    c.call("wait", 120)
    wet = report["running"] = status(c)
    require(wet["step"] > report["start"]["step"], "stalled simulation")
    require(
        wet["impacts"] > 0 and wet["splashes"] > 0 and wet["joined"] > 0,
        "incomplete waterfall or surf",
    )
    for command in (
        "dryfall",
        "waves 0",
        "tide false",
        "shoreeffect rain false",
        "shoreeffect evaporation false",
    ):
        c.command("flow " + command)
        c.call("wait", 3)
    sealed = report["closed"] = status(c)
    c.command("flow splash 0 63 10")
    c.call("wait", 145)
    quiet = report["closed_after_splash"] = status(c)
    for key in ("stored", "feed", "in", "out", "edits", "rain", "evap"):
        require(quiet[key] == sealed[key], f"isolated {key} changed")
    require(quiet["step"] > sealed["step"], "closed basin stalled")
    for command in ("fall 0 175 -11", "tide true", "waves 100"):
        c.command("flow " + command)
        c.call("wait", 3)
    c.call("wait", 150)
    running = report["restored"] = status(c)
    require(
        running["feed"] > quiet["feed"] and running["impacts"] > quiet["impacts"],
        "waterfall did not restart",
    )
    require(
        running["out"] > quiet["out"] and running["in"] > quiet["in"],
        "surf did not restart",
    )


def gates(c, guest=None, *, observe_dam=None):
    out = {}
    for place, box, wall, total, aperture, opening, closing in [
        ("dam", DAM, -99, 4488, (-99, 69, 18), "open", "close"),
        ("lab", TANK, 104, 800, (104, 71, 18), "equalize", "divide"),
    ]:
        for user in (c, guest) if guest else (c,):
            user.command("flow show " + place)
            user.call("wait", 15)
            user.call("wait-for", "loaded", "--timeout", 45)
        initial = c.blocks(box)
        require(
            sum(volume(initial).values()) == total,
            "use the fresh showcase with the reservoir closed",
        )
        solid = {
            p: v
            for p, v in initial.items()
            if p[0] != wall and not v.startswith("water")
        }
        observations = out[place] = []
        if place == "dam" and observe_dam:
            observe_dam(0)
        for action, ticks, actor in [
            (opening, 36, guest or c),
            (closing, 28, c),
            (opening, 125, c),
            (closing, 56, guest or c),
        ]:
            actor.command("flow show " + action)
            c.call("wait", ticks)
            server = c.status()
            require(
                server["units"] == total, f"{place} {action}: server budget {server}"
            )
            readings = []
            sill = []
            for user in (c, guest) if guest else (c,):
                blocks = user.blocks(box)
                wet = volume(blocks)
                require(
                    sum(wet.values()) == total,
                    f"{place} {action}: client budget {sum(wet.values())}",
                )
                require(
                    all(blocks.get(p) == v for p, v in solid.items()),
                    "changed a solid outside the gate",
                )
                require(
                    (blocks.get(aperture) == initial[aperture]) == (action == closing),
                    "wrong gate setting",
                )
                below = sum(v for p, v in wet.items() if p[0] > wall)
                require(below > 0, "no downstream water")
                readings.append(below)
                if place == "dam" and observe_dam:
                    # Reuse this exact client sample. A wet lip beside air
                    # can show water, but only a transfer proves a spill.
                    # The loaded box omits air in the blocks reply.
                    x, y, z0, _, _, z1 = GATE
                    sill.append(
                        [
                            [
                                h,
                                z,
                                wet.get((x + 1, h, z), 0),
                                blocks.get((x + 2, h, z), "air"),
                            ]
                            for h in (y, y - 1)
                            for z in range(z0, z1 + 1)
                        ]
                    )
            if action == closing:
                require(
                    len(set(readings)) == 1,
                    "settled clients disagree about stored volume downstream",
                )
            row = {
                "action": action,
                "downstream": readings,
                "server": server["units"],
                "steps": server["steps"],
            }
            if sill:
                row["sill_y_z_eighths_next_block"] = sill
            observations.append(row)
            if place == "dam" and observe_dam:
                observe_dam(len(observations))
            print(place, row, flush=True)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ctl", required=True)
    parser.add_argument("--socket", required=True)
    parser.add_argument("--out", type=Path, required=True)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument(
        "--gates", action="store_true", help="test both showcase gates on a fresh copy"
    )
    modes.add_argument(
        "--ridge",
        action="store_true",
        help="check LOD handoff from the pool to a ridge and back",
    )
    modes.add_argument("--shelf", action="store_true", help="sustained spring test")
    modes.add_argument(
        "--distant", action="store_true", help="unload a wet shelf and return"
    )
    parser.add_argument(
        "--frames", type=Path, help="new folder for shelf or ridge views"
    )
    parser.add_argument(
        "--observer-socket", help="second operator for the showcase gate test"
    )
    parser.add_argument("--disposable", action="store_true", required=True)
    args = parser.parse_args()
    if args.frames and not (args.shelf or args.ridge):
        parser.error("--frames needs --shelf or --ridge")
    if args.observer_socket and not args.gates:
        parser.error("--observer-socket needs --gates")
    c = Client(args.ctl, args.socket)
    report = {}
    with args.out.open("x", encoding="utf8") as log:
        try:
            if args.gates:
                require(args.socket != args.observer_socket, "use independent clients")
                g = (
                    Client(args.ctl, args.observer_socket)
                    if args.observer_socket
                    else None
                )
                report["gates"] = gates(c, g)
            elif args.shelf:
                shelf(c, report, args.frames)
            elif args.ridge:
                ridge(c, report, args.frames)
            elif args.distant:
                travel(c, report)
            else:
                exercise(c, report)
            report["ok"] = True
        finally:
            print(json.dumps(report, indent=2), file=log)


if __name__ == "__main__":
    main()
