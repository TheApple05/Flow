#!/usr/bin/env python3
"""Exercise Flow in an ALREADY RUNNING isolated creative test world.

    python tools/flow_basin.py --ctl PATH --socket ENDPOINT --disposable

Use a fresh flat Overworld with commands enabled. This overwrites the area
(-6,179,-3)..(6,187,3), changes the owner's mode and creates a spring.
Optionally connect a second client positioned near the basin beforehand.
Save and restart the owner externally, then repeat with --resume. That pass
only inspects the existing state. The controller never opens or quits a game.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys


INTERIOR = (-5, 180, -2, 5, 187, 2)
INITIAL = 5 * 5 * 4 * 8
GATE = {(0, 180, z) for z in (-1, 0, 1)}
SPRING = (-4, 186, 0)
# The inlet pours down one block during its first transport step. The block
# directly beneath the spring is wet even when the inlet itself has drained.
JET = (-4, 185, 0)


def require(condition, problem):
    if not condition:
        raise RuntimeError(problem)


class Client:
    def __init__(self, ctl, endpoint):
        self.prefix = [str(ctl), "--socket", endpoint]

    def call(self, *words):
        proc = subprocess.run(
            self.prefix + list(map(str, words)), capture_output=True, timeout=65,
            encoding="utf-8", creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        try:
            reply = json.loads(proc.stdout)
        except ValueError:
            raise RuntimeError(f"{words[0]} returned no JSON: {proc.stderr[:300]}") from None
        if proc.returncode or reply.get("error") or reply.get("ok") is False:
            raise RuntimeError(f"{words}: {reply.get('error', proc.stderr[:300])}")
        return reply

    def command(self, text):
        return self.call("command", "/" + text)

    def status(self):
        # The integrated owner receives command feedback directly. On a separate
        # server the acknowledgement precedes the actual chat packet.
        since = self.call("events", "--limit", 1)["last"]
        result = self.command("flow status")
        lines = result.get("chat", [])
        if not lines or "units=" not in lines[0]:
            self.call("wait-for", "chat", "units=", "--since", since, "--timeout", 8)
            lines = [event["text"] for event in self.call("events", "--since", since)["events"]
                     if event["event"] == "chat" and "units=" in event["text"]]
        for line in lines:
            if "Flow active" in line:
                values = {k: int(v) for k, v in re.findall(r"\b(\w+)=(-?\d+)", line)}
                if values.keys() >= {"units", "supplied", "springs", "steps"}:
                    return values
        raise RuntimeError("No fresh active Flow status with water and spring counters")

    def blocks(self, box=INTERIOR):
        return {(x, y, z): state.removeprefix("minecraft:")
                for x, y, z, state in self.call("blocks", *box)["blocks"]}


def volume(blocks):
    """Read actual client water levels independently of the server's counter."""
    water = {}
    for pos, state in blocks.items():
        if state.split("[")[0] == "water":
            level = re.search(r"level=(\d+)", state)
            amount = 8 - int(level[1]) if level else 8
            require(1 <= amount <= 8, f"unexpected flowing state {state} at {pos}")
            water[pos] = amount
    return water


def sides(water):
    return [sum(v for (x, _, _), v in water.items() if x * sign > 0) for sign in (-1, 1)]


def setup(owner):
    require(owner.call("state")["gamemode"] == "creative", "start a new creative world")
    owner.command("gamemode spectator @s")
    owner.call("wait", 5)
    require(owner.call("state")["gamemode"] == "spectator", "could not secure a flying camera")
    owner.command("tp @s 0.5 188 12.5")
    owner.call("wait", 5)
    owner.call("wait-for", "loaded", "--timeout", 45)
    require(owner.call("state")["player"]["block_pos"] == [0, 188, 12], "teleport failed")
    owner.call("look-at", 0.5, 182.5, 0.5)
    # Invisible, impassable walls keep the front of the tank legible.
    owner.command("fill -6 179 -3 6 187 3 barrier")
    owner.command("fill -6 179 -3 6 179 3 bedrock")
    owner.command("fill -5 180 -2 5 187 2 air")
    owner.command("fill 0 180 -2 0 184 2 bedrock")
    owner.command("fill 0 185 -2 0 187 2 barrier")
    owner.call("wait", 8)
    shell = owner.blocks((-6, 179, -3, 6, 187, 3))
    for x in range(-6, 7):
        for z in range(-3, 4):
            for y in range(179, 188):
                enclosed = abs(x) == 6 or abs(z) == 3 or x == 0
                expected = "bedrock" if y == 179 or (x == 0 and abs(z) < 3 and y <= 184) else (
                    "barrier[waterlogged=false]" if enclosed else None)
                require(shell.get((x, y, z)) == expected, f"bad tank at {(x, y, z)}")
    owner.command("flow region " + " ".join(map(str, INTERIOR)))
    owner.call("wait", 8)
    initial = owner.status()
    require(initial["units"] == initial["springs"] == initial["supplied"] == 0,
            f"expected an empty Flow region: {initial}")


def run_test(owner, observer, report):
    setup(owner)
    owner.command("fill -5 180 -2 -1 183 2 water")
    owner.call("wait", 20)
    closed = owner.status()
    water = volume(owner.blocks())
    require(closed["units"] == INITIAL and sides(water) == [INITIAL, 0],
            f"closed gate leak or failed fill: {closed}, client {sides(water)}")
    if observer:
        require(volume(observer.blocks()) == water, "observer must be watching this closed tank")
    report["closed"] = closed
    owner.command("fill 0 180 -1 0 180 1 air")
    # Four game ticks per solver pass. Check actual water across every column,
    # using one eighth as the resolution of the final equilibrium.
    for _ in range(30):
        owner.call("wait", 24)
        water = volume(owner.blocks())
        heights = [sum(water.get((x, y, z), 0) for y in range(180, 188))
                   for x in range(-5, 6) if x != 0 for z in range(-2, 3)]
        if min(heights) >= 15 and max(heights) <= 16 and all(water.get(p) == 8 for p in GATE):
            break
    else:
        raise RuntimeError(f"gate did not equalize: {sides(water)}, depths {min(heights)}..{max(heights)}")
    opened = owner.status()
    require(opened["steps"] > closed["steps"] and opened["supplied"] == 0
            and opened["units"] == sum(water.values()) == INITIAL,
            f"water discrepancy: {opened}, client {sum(water.values())}")
    report["equalized"] = dict(opened, left_right=sides(water), gate_units=24)
    owner.command("fill 0 180 -1 0 180 1 bedrock")
    owner.call("wait", 24)
    blocks = owner.blocks()
    water = volume(blocks)
    shut = owner.status()
    require(all(blocks.get(p) == "bedrock" for p in GATE), "gate failed to close")
    require(shut["units"] == sum(water.values()) == INITIAL and shut["supplied"] == 0,
            f"gate displacement lost water: {shut}, client {sum(water.values())}")
    if observer:
        remote = observer.blocks()
        require(sides(volume(remote)) == sides(water) and all(remote.get(p) == "bedrock" for p in GATE),
                "observer diverged after gate closure")
    report["reclosed"] = dict(shut, left_right=sides(water))
    require(SPRING not in blocks, "spring outlet is obstructed")
    owner.command("flow spring -4 186 0")
    owner.call("wait", 32)
    spring = owner.status()
    require(spring["supplied"] > 0 and spring["units"] == INITIAL + spring["supplied"],
            f"spring inflow mismatch: {spring}")
    report["inflow"] = spring


def check_spring(owner, observer, report):
    before = owner.status()
    owner.call("wait", 12)
    after = owner.status()
    blocks = owner.blocks()
    water = volume(blocks)
    require(before["springs"] == after["springs"] == 1 and after["steps"] > before["steps"],
            f"spring is not active: {before} -> {after}")
    require(after["units"] - before["units"] == after["supplied"] - before["supplied"],
            f"unaccounted flow: {before} -> {after}")
    require(all(blocks.get(p) == "bedrock" for p in GATE), "saved gate not closed")
    right = sides(water)[1]
    require(right > 0 and JET in water, "missing downstream water or spring")
    if "reclosed" in report:
        require(report["reclosed"]["left_right"][1] == right, "spring leaked into right basin")
    if observer:
        wet = volume(observer.blocks())
        require(sides(wet)[1] == right and JET in wet, "observer disagrees about spring or basin")
    report["spring"] = dict(after, right=right)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ctl", required=True, type=Path)
    parser.add_argument("--socket", required=True)
    parser.add_argument("--disposable", action="store_true", required=True,
                        help="confirm this is a disposable, isolated world")
    parser.add_argument("--observer-socket", help="second client already looking at the same site")
    parser.add_argument("--resume", action="store_true", help="only inspect a reopened basin world")
    parser.add_argument("--screenshot", type=Path, help="output PNG in a rendered session")
    args = parser.parse_args()
    require(args.socket != args.observer_socket, "observer must be a separate client")
    owner = Client(args.ctl, args.socket)
    observer = Client(args.ctl, args.observer_socket) if args.observer_socket else None
    report = {"resume": args.resume, "observer": bool(observer)}
    try:
        state = owner.call("state")
        require(state["player"] and state["dimension"] in ("minecraft:overworld", "overworld"),
                "open a disposable Overworld before testing")
        if not args.resume:
            run_test(owner, observer, report)
        check_spring(owner, observer, report)
        if args.screenshot:
            target = args.screenshot.resolve()
            require(not target.exists(), "choose a fresh screenshot path")
            owner.call("screenshot", target)
            require(target.is_file() and target.stat().st_size, "screenshot was not written")
        report["ok"] = True
    finally:
        print(json.dumps(report, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(f"Flow basin: {error}")
