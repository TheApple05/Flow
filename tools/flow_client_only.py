"""Show that a stock Horizon LAN host can serve a Flow Visuals guest.

Use the matching stock Windows release and an isolated native client-only
installation. Creates fresh game homes under a new output folder. Runs only
against the local host in the same process group. No account access.
"""

import argparse
import copy
import hashlib
import json
import tomllib
from pathlib import Path

from flow_basin import require, sides, volume
from flow_loopback import PLAYERS, instance, prepare
from flow_perf import scene
from flow_take import settings


# A launcher mod manifest only identifies the *guest*. Check the independent
# host binary as well, before it can open a world to LAN.
STOCK = {
    "66610a21ef0f07dd79a9c333f58d96a10c3b4186":
        "f149f171f05b75641248cfd9eda7c822fd1297b7568ab0b9e51a9ae00b015b9b",
    "0632bb989214233e82dcd837950a521c15d97d02":
        "5a43e1bce66bbbbc4b0fec07c0883328f50316e6d1728d1b679bf16fe0830568",
}


def underwater_blocks(client):
    return {
        k: v for k, v in client.blocks().items() if v.split("[")[0] == "water"
    }


def check(host, guest, output, report):
    host.command("gamemode spectator " + PLAYERS[1])
    host.command("tp " + PLAYERS[1] + " 0.5 185.0 7.5 180 32")
    guest.call("wait", 24)
    guest.call("wait-for", "loaded", "--timeout", 45)
    require(guest.call("state")["player"]["block_pos"] == [0, 185, 7], "guest position")
    guest.call("key", "f1", "tap")
    initial = host.blocks()
    require(sides(volume(initial)) == [800, 0], "initial stock reservoir")
    report["initial"] = 800
    for mode in ("smooth", "realistic", "voxel", "off", "smooth"):
        guest.command("flowstyle " + mode)
        guest.call("wait", 32)
        require(settings(guest)[0] == mode, "guest local settings " + mode)
        require(initial == guest.blocks() == host.blocks(), "style changed water blocks")
        report.setdefault("local_styles", []).append(mode)
        guest.call("screenshot", output / f"guest-{len(report['local_styles'])}-{mode}.png")
    host.call("screenshot", output / "stock.png")
    host.command("fill 0 180 -1 0 180 1 air")
    host.call("wait", 130)
    for _ in range(20):
        seen = underwater_blocks(guest)
        if seen == underwater_blocks(host) and any(x > 0 for x, _, _ in seen):
            break
        guest.call("wait", 8)
    else:
        raise RuntimeError("no matching downstream state")
    report["open_water_cells"] = len(seen)
    report["downstream_cells"] = sum(x > 0 for x, _, _ in seen)
    guest.call("screenshot", output / "open.png")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("client", "stock", "ctl", "resources", "output"):
        parser.add_argument("--" + name, required=True, type=lambda p: Path(p).resolve())
    parser.add_argument("--port", type=int, default=46439)
    args = parser.parse_args()
    args.lan, args.permissions = True, False
    require(args.client != args.stock, "use a separate stock client as the LAN host")
    require(not (args.stock.parent / "native-mods.json").exists(), "native LAN host")
    project = args.client.parent / "horizon-native-mods" / "flow"
    mod = tomllib.loads((project / "horizon-mod.toml").read_text(encoding="utf8"))
    require(mod["side"] == "client", "need Flow Visuals")
    report = prepare(args)
    with args.stock.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    require(digest == STOCK.get(report["horizon"]), "unverified stock LAN host")
    report["stock_sha256"] = digest
    report.update({"host": "stock", "guest": mod["name"], "ok": False})
    stock = copy.copy(args)
    stock.client = args.stock
    try:
        with instance(stock, "stock", PLAYERS[0], world="Visuals", seed=42) as host:
            scene(host, "stock")
            host.call("lan", "open", args.port, "commands")
            try:
                with instance(args, "visuals", PLAYERS[1], render_guest=True) as guest:
                    check(host, guest, args.output, report)
            finally:
                host.call("lan", "close")
        report["ok"] = True
    finally:
        (args.output / "result.json").write_text(
            json.dumps(report, indent=2) + "\n", encoding="utf8"
        )


if __name__ == "__main__":
    main()
