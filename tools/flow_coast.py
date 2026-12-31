"""Open and close a shoreline inlet in an isolated disposable Overworld."""
import argparse
import json
from pathlib import Path
import re

from flow_basin import Client, require, volume


def coast(c, x, z):
    c.command("gamemode spectator @s")
    c.command("flow disable")
    c.command("flow auto false")
    c.command(f"tp @s {x} 72 {z}")
    c.call("wait", 20)
    c.call("wait-for", "loaded", "--timeout", 60)
    area = c.blocks((x-6, 61, z-6, x+6, 63, z+6))
    points = [(a, b) for a in range(x-6, x+7) for b in range(z-6, z+7)
              if all(area.get((a, y, b), "") in ("water", "water[level=0]") for y in (61, 62))
              and (a, 63, b) not in area]
    require(points, "need exposed normal sea level with at least two water blocks")
    points.sort(key=lambda p: abs(p[0]-x)+abs(p[1]-z))
    # Keep automatic motion off until the control volume is isolated.
    for a, b in points[:6]:
        reply = c.command(f"flow coast {a} 62 {b} true").get("chat", [])
        if reply and reply[0].startswith("Flow coast at") and "true." in reply[0]:
            x, z = a, b
            break
    else:
        raise RuntimeError(f"no verified natural inlet here {reply[:1]}")
    # Leave the natural 2-deep anchor alone. Enclose its three unused faces
    # and separate the east contact from the ocean below and around it.
    c.command(f"fill {x+1} 61 {z-1} {x+6} 63 {z+1} stone")
    for dx, dz in ((-1, 0), (0, -1), (0, 1)):
        c.command(f"setblock {x+dx} 62 {z+dz} stone")
    c.command(f"fill {x+2} 62 {z} {x+5} 62 {z} air")
    c.call("wait", 10)
    c.command("flow auto true")
    c.command(f"flow wake {x} 62 {z}")
    box = (x+1, 62, z, x+5, 62, z)

    def counters():
        line = c.command("flow status")["chat"][0]
        status = {key: int(value) for key, value in re.findall(r"(\w+)=(\d+)", line)}
        require("coast_in" in status, "no coastal telemetry")
        return status

    def sample():
        # A solver pass can land between separate control commands. Read
        # gate and canal together, bracketed by matching inflow ledgers.
        for _ in range(8):
            before = counters()
            wet = volume(c.blocks(box))
            status = counters()
            if all(before[k] == status[k] for k in ("coast_in", "coast_out", "reserve")):
                gate = wet.pop((x+1, 62, z), 0)
                return {"downstream": sum(wet.values()), "gate": gate, **status}
            c.call("wait", 5)
        raise RuntimeError("could not obtain a stable inlet count")

    c.call("wait", 12)
    closed = sample()
    require(closed["downstream"] == 0, f"closed inlet leaked {closed}")
    c.command(f"setblock {x+1} 62 {z} air")
    c.call("wait", 84)
    opened = sample()
    require(opened["downstream"] > 0 and opened["coast_in"] > closed["coast_in"],
            f"ocean did not supply water {opened}")
    require(opened["downstream"] + opened["gate"] == opened["coast_in"] - closed["coast_in"],
            f"ocean balance {opened}")
    c.command(f"setblock {x+1} 62 {z} stone")
    c.call("wait", 20)
    sealed = sample()
    c.call("wait", 35)
    final = sample()
    require(sealed["coast_in"] == final["coast_in"] and
            sealed["downstream"] == final["downstream"] > 0, f"exchange after sealing {final}")
    require(final["downstream"] + final["reserve"] - closed["reserve"]
            == final["coast_in"] - closed["coast_in"], f"closure balance {final}")
    c.command(f"flow coast {x} 62 {z} false")
    return dict(anchor=[x, 62, z], closed=closed, opened=opened, sealed=sealed, final=final)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--disposable", action="store_true", required=True,
                   help="replaces seabed near X,Z at heights 61-63")
    p.add_argument("x", type=int)
    p.add_argument("z", type=int)
    args = p.parse_args()
    c = Client(args.ctl, args.socket)
    try:
        result = coast(c, args.x, args.z)
        with args.out.open("x", encoding="utf-8") as f:
            print(json.dumps(result, sort_keys=True), file=f)
        print(result)
    finally:
        c.command("flow auto false")


if __name__ == "__main__":
    main()
