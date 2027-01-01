"""Test displacement, ice, a seep, a seasonal spring and a bucket on a disposable Overworld."""
import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require, volume
from flow_review import feedback


def start(c):
    require(c.call("state")["gamemode"] in ("creative", "spectator"), "use creative")
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 149 5.5")
    c.call("wait", 10)
    c.call("wait-for", "loaded", "--timeout", 40)
    require(c.call("state")["player"]["block_pos"] == [0, 149, 5], "teleport failed")
    c.command("flow disable")
    c.command("flow auto false")
    c.command("weather clear")
    c.command("time set noon")


def reserve(c):
    # A 1-cell pocket is completely enclosed until the east gate opens.
    box = (-1, 139, -1, 2, 141, 1)
    c.command("fill -1 139 -1 2 141 1 bedrock")
    c.command("flow auto true")
    c.command("setblock 0 140 0 water")
    c.call("wait", 12)
    require(sum(volume(c.blocks(box)).values()) == 8, "water missing")
    c.command("setblock 0 140 0 stone")
    c.call("wait", 12)
    lines = c.command("flow status").get("chat", [])
    pending = next((int(m[1]) for line in lines if (m := re.search("reserve=([0-9]+)", line))), None)
    require(pending == 8, f"expected eight held units, got {pending}")
    c.command("setblock 1 140 0 air")
    c.call("wait", 16)
    received = volume(c.blocks(box))
    require(received == {(1, 140, 0): 8}, f"expected release into empty pocket {received}")
    # Removing the water into air must not return it to the reservoir.
    c.command("setblock 1 140 0 air")
    c.call("wait", 20)
    require(not volume(c.blocks(box)), "water was recreated after removal")
    c.command("flow auto false")
    return {"displaced": pending, "released": 8, "after_removal": 0}


def bucket(c):
    # Actual survival right-clicks. Creating a water block by command cannot
    # check item use, player pickup, or the regional displacement path.
    for cmd in ("flow disable", "flow auto false", "fill 3 179 3 5 180 5 stone",
                "setblock 4 180 4 air", "flow region 4 180 4 4 180 4",
                "tp @s 4.5 181 3.5", "gamemode survival @s"):
        c.command(cmd)
    result = []
    try:
        c.call("wait", 8)
        c.call("give", "minecraft:water_bucket", 1)
        c.call("wait", 5)
        c.call("select", "water_bucket")
        for aim, item, block, units in ((None, "water_bucket", "air", 0),
                                        (180, "bucket", "water[level=0]", 8),
                                        (180.5, "water_bucket", "air", 0)):
            if aim is not None:
                c.call("look-at", 4.5, aim, 4.5)
                c.call("wait", 3)
                c.call("use-item")
                c.call("wait", 10)
            held = c.call("inventory")["held"]
            state = c.call("block", 4, 180, 4)
            status = c.status()
            require(held == {"item": "minecraft:" + item, "count": 1}, f"held {held}")
            require(state["loaded"] and state["state"] == "minecraft:" + block, str(state))
            require(status["units"] == units and status["supplied"] == status["returned"] == 0,
                    f"bucket balance {status}")
            result.append({"item": held["item"], "block": state["state"], "units": units})
    finally:
        c.command("gamemode spectator @s")
    return result


def freeze(c):
    # Same full pool through a warm then cold biome, with weather clear.
    box = (-1, 146, -1, 1, 146, 1)
    c.command("fill -2 145 -2 2 146 2 stone")
    c.command("fill -1 146 -1 1 149 1 air")
    c.command("fillbiome -9 136 -9 9 155 9 plains")
    c.command("flow region -1 146 -1 1 147 1")
    c.command("flow effect freeze true")
    c.command("fill -1 146 -1 1 146 1 water")
    c.call("wait", 48)
    start_state = c.status()
    require(start_state["units"] == 72 and start_state["frozen"] == 0, "warm water missing")
    c.command("fillbiome -9 136 -9 9 155 9 snowy_plains")
    c.call("wait", 65)
    after = c.status()
    require(after["frozen"] > 0 and after["units"] + after["frozen"] == 72,
            f"bad ice conversion {after}")
    c.command("flow effect freeze false")
    c.call("wait", 12)
    cells = c.blocks(box)
    ice = sum(s == "ice" for s in cells.values())
    liquid = sum(volume(cells).values())
    require(ice > 0 and 8*ice + liquid == 72, "conversion absent on client")
    return {"warm": start_state, "cold": after, "ice_blocks": ice, "liquid": liquid}


def seep(c):
    # One exposed soil column recharges, while a sheltered outlet spends it.
    c.command("fillbiome -9 136 -9 9 155 9 plains")
    c.command("fill -2 150 -1 3 153 1 bedrock")
    c.command("setblock 0 150 0 dirt")
    c.command("fill 0 151 0 0 153 0 air")
    c.command("fill 2 151 0 2 152 0 air")
    c.command("flow region 0 150 0 2 153 0")
    c.command("flow effect rain true")
    c.command("flow effect groundwater true")
    c.command("weather rain")
    c.call("wait", 180)
    charged = c.status()
    require(charged["groundwater"] > 0 and charged["units"] == 0,
            f"missing recharge {charged}")
    c.command("flow effect rain false")
    c.command("weather clear")
    c.command("flow seep 2 151 0")
    c.call("wait", 110)
    released = c.status()
    require(released["units"] > 0 and released["groundwater"] + released["units"]
            == charged["groundwater"], f"seep balance {released}")
    return {"charged": charged, "released": released}


def recharge(c):
    # One exposed dirt column beside a covered 24-block high catch tank.
    # Rain reaches only the soil. A solid plug initially blocks the spring.
    tank = (-5, 155, -1, -3, 180, -1)
    for cmd in ("weather clear", "fillbiome -8 154 -4 0 182 3 plains",
                "fill -6 154 -2 -2 181 0 bedrock", "setblock -5 155 -1 dirt",
                "fill -5 156 -1 -5 181 -1 air", "fill -3 155 -1 -3 178 -1 air",
                "flow region -5 155 -1 -3 180 -1", "flow effect rain true",
                "flow effect groundwater true", "flow recharge -3 179 -1 1",
                "weather rain"):
        c.command(cmd)
    c.call("wait", 260)
    c.command("flow effect rain false")
    c.command("weather clear")
    c.call("wait", 24)
    held = c.status()
    require(held["groundwater"] > 0 and held["springs"] == 1 and held["units"] == 0,
            f"blocked spring did not hold recharge {held}")
    c.command("setblock -3 179 -1 air")
    c.call("wait", 28)
    flowing = c.status()
    require(flowing["groundwater"] < held["groundwater"], f"spring did not draw {flowing}")
    c.call("wait", 24 * held["groundwater"])
    dry = c.status()
    require(dry["groundwater"] == 0, f"expected a depleted store {dry}")
    c.call("wait", 60)
    floor = c.status()
    steps = floor["steps"] - dry["steps"]
    require(steps > 0 and floor["units"] - dry["units"] == steps,
            f"wrong dry supply {dry} -> {floor}")
    c.command("flow remove -3 179 -1")
    c.call("wait", 32)
    closed = c.status()
    observed = sum(volume(c.blocks(tank)).values())
    require(closed["springs"] == 0 and observed == closed["units"]
            and observed == closed["supplied"] - held["supplied"],
            f"missing water at shutdown {observed} {closed}")
    return {"held": held, "flowing": flowing, "dry": dry, "floor": floor,
            "closed": closed, "observed": observed}


def rainfall(c):
    # The left column is exposed soil. A bedrock roof seals the second column.
    # The weather sampler visits one of the two each second.
    def totals():
        counts = feedback(c, "weather", "Flow weather")
        return {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", counts)}

    for cmd in ("weather clear", "time set noon", "fillbiome 2 154 0 9 164 4 plains",
                "fill 3 154 0 6 160 2 bedrock", "fill 4 155 1 5 155 1 dirt",
                "fill 4 156 1 5 159 1 air", "setblock 4 160 1 air",
                "flow region 4 155 1 5 159 1", "flow effect rain true",
                "flow climate intensity 2", "flow climate replenishment 1",
                "flow effect groundwater true", "weather rain"):
        c.command(cmd)
    c.call("wait", 184)
    c.command("flow effect rain false")
    c.call("wait", 24)
    absorbed = totals()
    require(absorbed["exposed"] == 1 and absorbed["infiltrated"] > 0
            and absorbed["curtailed"] > 0 and not absorbed["runoff"],
            f"soil or roof catchment {absorbed}")
    require(c.status()["units"] == 0, "disabled flooding generated runoff")
    for cmd in ("flow effect flooding true", "flow climate absorption 0", "flow effect rain true"):
        c.command(cmd)
    c.call("wait", 112)
    c.command("flow effect rain false")
    c.command("weather clear")
    c.call("wait", 24)
    storm = totals()
    wet = c.status()
    require(storm["runoff"] > 0 and storm["infiltrated"] == absorbed["infiltrated"],
            f"unexpected infiltration with absorption disabled {storm}")
    observed = sum(volume(c.blocks((4, 155, 1, 5, 159, 1))).values())
    require(observed == wet["units"] and observed + wet["groundwater"] == storm["precipitation"],
            f"storm imbalance {observed} {wet} {storm}")
    c.command("flow effect flooding false")
    c.command("fillbiome 2 154 0 9 164 4 desert")
    c.command("flow effect drought true")
    c.call("wait", 430)
    hot = totals()
    after = c.status()
    require(hot["drought_out"] > 0 and after["groundwater"] + hot["drought_out"]
            == wet["groundwater"] and after["units"] == observed,
            f"hot weather imbalance {after} {hot}")
    return {"soil": absorbed, "storm": storm, "surface": observed,
            "groundwater": wet["groundwater"], "hot": hot, "remaining": after["groundwater"]}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--disposable", action="store_true", required=True,
                   help="edits blocks, biome, mode, inventory and weather near the origin at y=136..182")
    p.add_argument("--only", choices=["reserve", "freeze", "seep", "recharge", "rainfall", "bucket"])
    args = p.parse_args()
    c = Client(args.ctl, args.socket)
    start(c)
    results = {}
    with args.out.open("x", encoding="utf-8") as f:
        for test in (reserve, freeze, seep, recharge, rainfall, bucket):
            if not args.only or args.only == test.__name__:
                try:
                    results[test.__name__] = test(c)
                except (RuntimeError, KeyError) as exc:
                    results[test.__name__] = {"error": str(exc)}
                    c.command("flow auto false")
                print(test.__name__, results[test.__name__], flush=True)
        print(json.dumps(results, sort_keys=True), file=f)
    if any("error" in test for test in results.values()):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
