"""Record a disposable basin after setup. Start the stock and mod worlds separately."""
import argparse
import json
from pathlib import Path
import time

from flow_basin import Client, INTERIOR, require, sides, volume


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--mode", choices=["stock", "disabled", "flow"], required=True)
    p.add_argument("--disposable", action="store_true", required=True)
    p.add_argument("--prepared", action="store_true", help="already filled with HUD hidden")
    args = p.parse_args()
    out = args.out
    out.mkdir(parents=True)
    c = Client(args.ctl, args.socket)
    if not args.prepared:
        require(c.call("state")["gamemode"] == "creative", "use fresh creative Overworld")
        for cmd in ("time set noon", "weather clear", "gamemode spectator @s",
                    "tp @s 0.5 186.0 9.2 180 29"):
            c.command(cmd)
        c.call("wait", 10)
        c.call("wait-for", "loaded", "--timeout", 45)
        for cmd in ("fill -6 179 -3 6 187 3 barrier", "fill -6 179 -3 6 179 3 bedrock",
                    "fill -5 180 -2 5 187 2 air", "fill 0 180 -2 0 184 2 bedrock",
                    "fill 0 185 -2 0 187 2 barrier"):
            c.command(cmd)
        if args.mode != "stock":
            c.command("flow region " + " ".join(map(str, INTERIOR)))
            if args.mode == "disabled":
                c.command("flow disable")
                c.command("flowstyle off")
        c.command("fill -5 180 -2 -1 183 2 water")
        c.call("key", "f1", "tap")
        c.call("wait", 50)
    c.command("time set noon")
    require(sides(volume(c.blocks())) == [800, 0], "expected full left basin")
    stats = []
    for _ in range(3):
        summary = c.call("bench", 4)
        stats.append({k: summary[k] for k in ("frames", "avg_fps", "low_1pct_fps", "max_ms",
                                               "p50_ms", "p95_ms", "p99_ms", "seconds")})
    (out / "closed.json").write_text(json.dumps(stats, indent=2))
    times = []
    start = time.monotonic()
    for i in range(161):
        time.sleep(max(0, start + i / 4 - time.monotonic()))
        if i == 4:
            c.command("fill 0 180 -1 0 180 1 air")
        if i == 140:
            c.command("fill 0 180 -1 0 180 1 bedrock")
        if i == 148 and args.mode == "flow":
            c.command("flow spring -4 186 0")
        c.call("screenshot", (out / f"{i:04}.png").resolve())
        times.append(round(time.monotonic() - start, 3))
        if i in (0, 135, 145, 160):
            print(i, sides(volume(c.blocks())), c.status() if args.mode == "flow" else "", flush=True)
    (out / "times.json").write_text(json.dumps(times))


if __name__ == "__main__":
    main()
