"""Extend the running two-operator dedicated flow_basin test with a village flood.

Use only on a disposable server with a connected spectator and host. Both
clients need commands. This replaces the basin, dam and village test sites.
"""
import argparse
import json
from pathlib import Path

import flow_basin as b
import flow_dam as d


def reverse(c, g):
    g.command("flow remove -4 186 0")
    c.call("wait", 20)
    before = g.status()
    b.require(before["springs"] == 0, "failed to stop supply")
    out = {"before": before}
    for mat, actor in [("air", g), ("bedrock", c)]:
        actor.command("fill 0 180 -1 0 180 1 " + mat)
        c.call("wait", 70)
        st = actor.status()
        print(st, flush=True)
        sides = []
        for player in (c, g):
            w = b.volume(player.blocks())
            print(sum(w.values()), b.sides(w), flush=True)
            sides.append(b.sides(w))
            b.require(sum(w.values()) == st["units"] == before["units"], "lost volume")
        out[mat] = {"clients": sides, "server": st}
    b.require(sides[0] == sides[1], "inconsistent gate levels")
    return out


def village(c, g, ctl, endpoint):
    g.command("tp @s 9.5 80 119.5")

    class Builder(b.Client):
        def command(self, text):
            result = super().command(text)
            self.call("wait", 2)
            return result

    d.build(Builder(ctl, endpoint))
    out = {}
    for stage in ["closed", "open", "reclosed"]:
        if stage == "open":
            g.command("fill " + d.GATE + " air")
            c.call("wait", 165)
        if stage == "reclosed":
            c.command("fill " + d.GATE + " spruce_planks")
            c.call("wait", 70)
        record = {}
        for player, key in ((g, "guest"), (c, "host")):
            row = d.snapshot(player)
            solid = row.pop("solid")
            if key == "guest" and stage == "closed":
                saved = solid
            record[key] = dict(row, builds_intact=solid == saved)
        record["server"] = c.status()
        out[stage] = record
        print(stage, record, flush=True)
    g.command("flow spring -13 72 100")
    c.call("wait", 45)
    out["inflow"] = c.status()
    for stage in ("closed", "open", "reclosed"):
        record = out[stage]
        for key in ("guest", "host"):
            b.require(record[key]["total"] == record["server"]["units"] == 4488,
                      f"unbalanced {stage} dam")
            b.require(record[key]["builds_intact"], "changed building")
            b.require((record[key]["village"] > 0) == (stage != "closed"), "unexpected flood")
    b.require(out["reclosed"]["guest"] == out["reclosed"]["host"], "gate mismatch")
    b.require(out["inflow"]["supplied"] > 0 and
              out["inflow"]["units"] == 4488 + out["inflow"]["supplied"], "bad spring")
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ctl", required=True)
    parser.add_argument("--socket", required=True)
    parser.add_argument("--observer-socket", required=True)
    parser.add_argument("--disposable", action="store_true", required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    b.require(args.socket != args.observer_socket, "need two clients")
    host = b.Client(args.ctl, args.socket)
    guest = b.Client(args.ctl, args.observer_socket)
    with args.out.open("x", encoding="utf-8") as log:
        result = {"reverse": reverse(host, guest), "village": village(host, guest, args.ctl, args.socket)}
        print(json.dumps(result, sort_keys=True), file=log)


if __name__ == "__main__":
    main()
