"""Build and exercise the dam on a disposable seed-42 test-terrain Overworld."""
import argparse
import json
import time
from pathlib import Path

from flow_basin import Client, require, volume

BOX = (-14, 65, 92, 14, 72, 108)
GATE = "-3 68 98 -3 70 102"


def build(c):
    require(c.call("state")["gamemode"] in ("creative", "spectator"), "fresh creative world only")
    c.command("gamemode spectator @s")
    c.command("tp @s 9.5 80 119.5")
    c.call("wait", 10)
    c.call("wait-for", "loaded", "--timeout", 45)
    require(c.call("state")["player"]["block_pos"] == [9, 80, 119], "camera teleport failed")
    c.call("look-at", 0, 67, 100)
    for cmd in ("time set 3400", "weather clear", "flow disable", "flow auto false"):
        c.command(cmd)

    def fill(x1, y1, z1, x2, y2, z2, material):
        c.command(f"fill {x1} {y1} {z1} {x2} {y2} {z2} {material}")

    fill(-20, 65, 87, 19, 81, 113, "air")
    fill(-19, 61, 88, 19, 64, 113, "dirt")
    fill(-19, 64, 88, 19, 64, 113, "grass_block")
    fill(-19, 65, 88, 18, 66, 112, "dirt")
    fill(-19, 67, 88, 18, 67, 112, "grass_block")
    fill(-19, 67, 89, -4, 70, 111, "stone")
    fill(-19, 71, 89, -4, 71, 111, "grass_block")
    fill(-14, 68, 92, -4, 72, 108, "air")
    fill(-2, 65, 92, 14, 72, 108, "air")
    fill(-14, 67, 92, -4, 67, 108, "gravel")
    fill(-3, 65, 91, -3, 71, 109, "stone_bricks")
    fill(-2, 65, 98, 14, 65, 102, "gravel")
    for z in (92, 97, 103, 108):
        fill(-3, 67, z, -2, 72, z, "polished_andesite")
        c.command(f"setblock -2 73 {z} lantern")
    fill(-3, 71, 98, -3, 71, 102, "stripped_spruce_log[axis=z]")
    fill(-3, 68, 98, -3, 70, 102, "spruce_planks")
    for x, z in ((3, 94), (10, 95), (10, 106)):
        fill(x-2, 65, z-2, x+2, 65, z+2, "cobblestone")
        fill(x-2, 66, z-2, x+2, 68, z+2, "birch_planks")
        fill(x-1, 66, z-1, x+1, 68, z+1, "air")
        for dx in (-2, 2):
            for dz in (-2, 2):
                fill(x+dx, 66, z+dz, x+dx, 68, z+dz, "spruce_log")
            c.command(f"setblock {x+dx} 67 {z} glass")
        for i in range(4):
            fill(x-3+i, 69+i, z-3, x+3-i, 69+i, z+3, "dark_oak_planks")
        fill(x, 66, z+2, x, 67, z+2, "air")
        c.command(f"setblock {x+1} 67 {z+2} glass")
        c.command(f"setblock {x-1} 67 {z+2} glass")
        c.command(f"setblock {x} 66 {z} lantern")
    for x, y, z in ((-17,72,93), (-16,72,101), (-10,72,110), (2,68,89), (16,68,103)):
        fill(x-2, y+3, z-2, x+2, y+4, z+2, "oak_leaves[persistent=true]")
        fill(x-1, y+5, z-1, x+1, y+5, z+1, "oak_leaves[persistent=true]")
        fill(x, y, z, x, y+3, z, "oak_log")
    c.command("flow region " + " ".join(map(str, BOX)))
    c.command("flow effect rocking true")
    c.command("flow effect surge true")
    c.call("wait", 12)
    require(c.status()["units"] == 0, "new region must be dry")
    c.command("fill -14 68 92 -4 70 108 water")
    c.call("wait", 22)
    c.command("summon minecraft:oak_boat -7 71.1 100")
    c.call("wait", 18)


def snapshot(c):
    blocks = c.blocks(BOX)
    wet = volume(blocks)
    return dict(total=sum(wet.values()), reservoir=sum(v for (x, _, _), v in wet.items() if x < -3),
                village=sum(v for (x, _, _), v in wet.items() if x > -3),
                solid={k: v for k, v in blocks.items() if k not in wet and k[0] != -3})


def capture(c, out, before, solid):
    """Sample rendered frames in real time. Keep actual sample timestamps."""
    frames = out / "frames"
    frames.mkdir()
    times = []
    measurements = {"closed": before}
    start = time.monotonic()
    gate = False
    closed = False
    spring = False
    while True:
        elapsed = time.monotonic() - start
        if elapsed >= 15:
            break
        if not gate and elapsed >= 1.5:
            c.command("fill " + GATE + " air")
            gate = True
        if not closed and elapsed >= 10.5:
            for stage in ("open", "reclosed"):
                scene = snapshot(c)
                require(scene.pop("solid") == solid, "structure changed")
                require(scene["total"] == before["total"], f"lost water {scene}")
                require(scene["village"] > 0, "dam did not spill")
                measurements[stage] = scene
                if stage == "open":
                    c.command("fill " + GATE + " spruce_planks")
                    c.call("wait", 5)
            closed = True
        if not spring and elapsed >= 12:
            c.command("flow spring -13 72 100")
            spring = True
        c.call("screenshot", frames / f"{len(times):04}.png")
        times.append(round(time.monotonic() - start, 4))
        time.sleep(max(0, start + len(times) / 12 - time.monotonic()))
    status = c.status()
    require(status["units"] == before["total"] + status["supplied"] and status["supplied"] > 0,
            f"inflow mismatch {status}")
    measurements["spring"] = status
    (out / "times.json").write_text(json.dumps(times))
    (out / "dam.json").write_text(json.dumps(measurements, indent=2) + "\n")
    print(len(times), measurements)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--disposable", action="store_true", required=True,
                   help="overwrites terrain on and around (-20,61,87)..(19,81,113)")
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--record", action="store_true", help="record 15 seconds after building")
    p.add_argument("--build-only", action="store_true")
    p.add_argument("--open-only", action="store_true")
    args = p.parse_args()
    out = args.out.resolve()
    out.mkdir(exist_ok=args.open_only)
    c = Client(args.ctl, args.socket)
    if not args.open_only:
        build(c)
        c.call("screenshot", out / "closed.png")
    before = snapshot(c)
    solid = before.pop("solid")
    require(before["reservoir"] == before["total"] == 4488, f"bad fill {before}")
    if args.build_only:
        print(before)
        return
    if args.record:
        capture(c, out, before, solid)
        return
    report = {"closed": before}
    c.command("fill " + GATE + " air")
    for i in range(1, 9):
        c.call("wait", 20)
        scene = snapshot(c)
        require(scene.pop("solid") == solid, "structure changed")
        require(scene["total"] == before["total"], f"unexpected water change {scene}")
        if i in (1, 4, 8):
            report[str(i)] = scene
            c.call("screenshot", out / f"flood-{i}.png")
    require(report["8"]["village"] > 0, "village did not flood")
    c.command("fill " + GATE + " spruce_planks")
    c.call("wait", 24)
    after = snapshot(c)
    require(after.pop("solid") == solid and after["total"] == before["total"], "gate lost water")
    report["reclosed"] = after
    c.command("flow spring -13 72 100")
    c.call("wait", 32)
    status = c.status()
    require(status["units"] == before["total"] + status["supplied"] and status["supplied"] > 0,
            f"inflow mismatch {status}")
    report["spring"] = status
    c.call("screenshot", out / "spring.png")
    print(report)
    (out / "dam.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
