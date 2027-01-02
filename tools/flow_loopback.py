"""Run the multiplayer water tests on a fresh, loopback-only local server.

Pass an existing isolated test server's configuration directory with eula.txt,
ops.json and whitelist.json for the two offline test players. No live world,
credentials or resource files are copied. The output directory must be new.
Use only an export and client you trust. Both run native code on this computer.
"""

import argparse
import json
import os
import shutil
import socket
import subprocess
import time
from contextlib import contextmanager
from pathlib import Path

import flow_basin as b
import flow_pair as pair

PLAYERS = ("flowhost", "flowguest")
HOST = "127.0.0.1"
# Confirm bind, pinger and HORIZON_TEST_LOOPBACK for each revision in
# crates/horizon-client/src/lan/mod.rs before adding a new build.
LOOPBACK_REVISIONS = {
    "66610a21ef0f07dd79a9c333f58d96a10c3b4186",
    "0632bb989214233e82dcd837950a521c15d97d02",
}


def prepare(args):
    locations = (
        [args.client.parent] if args.lan else [args.server.parent, args.client.parent]
    )
    server_id = None
    for directory in locations:
        manifest = json.loads((directory / "native-mods.json").read_text())
        b.require(
            not manifest["left_out"] and not manifest["trial_build"],
            "incomplete native build",
        )
        b.require([m["id"] for m in manifest["mods"]] == ["flow"], "expected only Flow")
        identity = (manifest["horizon"], manifest["mods"][0]["sha256"])
        if server_id is None:
            server_id = identity
        b.require(
            server_id == identity, "client and server must use the same Flow package"
        )
    with socket.socket() as probe:
        probe.bind((HOST, args.port))
    receipt = {"horizon": server_id[0], "mod_source": server_id[1]}
    if args.lan:
        # Loopback-only binding and multicast suppression verified in this
        # installed version's crates/horizon-client/src/lan/mod.rs.
        b.require(
            server_id[0] in LOOPBACK_REVISIONS,
            "verify the loopback-only switch on this build first",
        )
        args.output.mkdir()
        return receipt
    b.require(
        (args.config / "eula.txt").read_text().strip() == "eula=true",
        "an existing accepted isolated test configuration is required",
    )
    for file in ("ops.json", "whitelist.json"):
        names = [user["name"] for user in json.loads((args.config / file).read_text())]
        b.require(
            sorted(names) == sorted(PLAYERS), "expected exactly the two test players"
        )
    session = args.output / "session"
    args.output.mkdir()
    session.mkdir()
    for file in ("ops.json", "whitelist.json", "eula.txt"):
        shutil.copyfile(args.config / file, session / file)
    (session / "server.properties").write_text(
        f"server-ip={HOST}\nserver-port={args.port}\n"
        "white-list=true\nenforce-whitelist=true\nmax-players=2\nonline-mode=false\n"
        "enable-rcon=false\nenable-query=false\nmanagement-server-enabled=false\n"
        "level-type=minecraft\\:flat\nlevel-seed=42\nspawn-protection=0\n"
        "simulation-distance=3\nview-distance=3\ngamemode=creative\n",
        encoding="ascii",
    )
    return receipt


def wait_for(process, check, what, seconds=75):
    until = time.monotonic() + seconds
    last = ""
    while time.monotonic() < until and process.poll() is None:
        try:
            if check():
                return
        except (OSError, RuntimeError) as exc:
            last = str(exc)[:160]
        time.sleep(0.4)
    raise RuntimeError(f"{what} failed, process={process.poll()} {last}")


@contextmanager
def instance(
    args,
    label,
    kind,
    *,
    world="CascadeCove",
    seed=743712,
    render_guest=False,
    before_join=None,
):
    server = kind == "server"
    integrated = args.lan and kind == PLAYERS[0]
    directory = args.output / ("session" if server else kind)
    directory.mkdir(exist_ok=True)
    logfile = args.output / f"{label}-{kind}.log"
    endpoint = str(args.output / f"{kind}-{label}.sock")
    control = b.Client(args.ctl, endpoint)
    if server:
        cmd = [
            args.server,
            "--resources",
            getattr(
                args, "server_resources", args.server.parent / ".local/horizon-client/26.4.1"
            ),
        ]
    else:
        render = (
            integrated
            or render_guest
            # Both observers inspect the rendered hull and its boarding
            # state. Headless clients only receive the simulation packet.
            or getattr(args, "boats", False)
            or getattr(args, "swimmers", False)
            or (getattr(args, "dam_boat", False) and label == "visit")
            or (args.permissions and label == "reload" and kind == PLAYERS[1])
        )
        width, height = getattr(args, "capture_size", (960, 540))
        view_args = (
            ["--offscreen", "--width", str(width), "--height", str(height), "--agent-fps", "24"]
            if render
            else ["--headless"]
        )
        join = (
            ["--world", world, "--creative", "--seed", str(seed)]
            if integrated
            else ["--server", f"{HOST}:{args.port}"]
        )
        cmd = [
            args.client,
            *view_args,
            "--control-socket",
            endpoint,
            *join,
            "--name",
            kind,
            "--resources",
            args.resources,
            "--render-distance",
            str(getattr(args, "render_distance", 3)),
            "--no-pause",
            "--no-experimental-warning",
        ]
    cmd += ["--game-dir", directory, "--home", args.output / f"{kind}-home"]
    if server:
        # Options after --dedicated go to the dedicated argument parser.
        cmd += ["--dedicated", "--nogui"]
    with logfile.open("xb") as out:
        p = subprocess.Popen(
            cmd,
            cwd=directory,
            env={**os.environ, "HORIZON_TEST_LOOPBACK": "1"},
            stdin=subprocess.PIPE,
            stdout=out,
            stderr=subprocess.STDOUT,
            text=True,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)
            | getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0),
        )
        try:
            if server:

                def listening():
                    with socket.create_connection((HOST, args.port), timeout=1):
                        return True

                wait_for(p, listening, "local server")
                yield p
            else:
                if before_join:
                    wait_for(p, lambda: before_join(control), f"{kind} world prompt")
                wait_for(p, lambda: control.call("state").get("player"), kind)
                control.call("wait-for", "loaded", "--timeout", 45)
                yield control
        finally:
            if p.poll() is None:
                try:
                    if server:
                        p.stdin.write("stop\n")
                        p.stdin.flush()
                    else:
                        control.call("quit")
                except (OSError, RuntimeError, subprocess.TimeoutExpired):
                    if not server:
                        p.terminate()
            try:
                p.wait(timeout=90 if server else 18)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()
                raise
            b.require(
                p.returncode == 0,
                f"{kind} exited {p.returncode}, inspect {logfile.name}",
            )


@contextmanager
def connected(args, label):
    with instance(args, label, PLAYERS[0]) as host:
        if label == "load" and getattr(args, "boats", False):
            # Both fresh boat trials step the spring by solver time. Never
            # freeze the restart or let guest launch time set the dose.
            host.call("wait", 24)
            host.command("tick freeze")
        with instance(args, label, PLAYERS[1]) as guest:
            guest.command("gamemode spectator @s")
            guest.call("wait", 5)
            b.require(
                guest.call("state")["gamemode"] == "spectator",
                "guest must have test operator privileges",
            )
            yield host, guest


def exercise(args, report):
    with instance(args, "first", "server"):
        with connected(args, "basin") as (host, guest):
            guest.command("tp @s 0.5 188 12.5")
            guest.call("wait", 12)
            b.run_test(host, guest, report)
            b.check_spring(host, guest, report)
            print("Basin gates, observer and spring passed", flush=True)
        with connected(args, "rejoin") as (host, guest):
            b.check_spring(host, guest, report.setdefault("rejoin", {}))
            print("Both rejoined", flush=True)
    with (
        instance(args, "restart", "server"),
        connected(args, "restart") as (host, guest),
    ):
        b.check_spring(host, guest, report.setdefault("restart", {}))
        print("Dedicated restart passed", flush=True)
        report["reverse"] = pair.reverse(host, guest)
        report["dam"] = pair.village(host, guest, args.ctl, host.prefix[-1])
        print("Guest gate, village and builds passed", flush=True)


def lan(args, report):
    from flow_cove_run import gates, status
    from flow_cove_server import install, resumed

    world = args.output / PLAYERS[0] / "saves" / "CascadeCove"
    report["world_sha256"] = install(args.showcase, world)
    report["mode"] = "integrated loopback"
    with instance(args, "integrated", PLAYERS[0]) as c:
        c.call("wait", 62)
        report["shore"] = status(c)
        c.call("lan", "open", args.port, "commands")
        try:
            with instance(args, "visitor", PLAYERS[1]) as g:
                g.call("wait", 29)
                report["guest"] = status(g)
                report["gates"] = gates(c, g)
            with instance(args, "rejoin", PLAYERS[1]) as g:
                resumed(c, g, report.setdefault("rejoined", {}))
        finally:
            c.call("lan", "close")
    print("Local host and guest closed", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--lan",
        action="store_true",
        help="single-player host with a loopback guest on the pinned SDK",
    )
    for key in ("client", "ctl", "resources", "output"):
        parser.add_argument("--" + key, required=True, type=lambda p: Path(p).resolve())
    for key in ("server", "config"):
        parser.add_argument("--" + key, type=lambda p: Path(p).resolve())
    parser.add_argument("--port", type=int, default=46429)
    parser.add_argument(
        "--recover-to-stock",
        type=lambda p: Path(p).resolve(),
        metavar="STOCK_CLIENT",
        help="displace water, restore, release and play a copy with stock client and server",
    )
    parser.add_argument(
        "--swimmers",
        action="store_true",
        help="dedicated two-player wading, armor and resistance isolation in a fresh pool",
    )
    parser.add_argument(
        "--boats",
        action="store_true",
        help="dedicated boat load, restart, capsize and recovery test",
    )
    parser.add_argument(
        "--driver-crest",
        action="store_true",
        help="with --boats and --showcase, test an occupied hull in a fixed shallow crest",
    )
    parser.add_argument(
        "--dam-boat",
        action="store_true",
        help="observe an unoccupied boat during the two-player showcase gate test",
    )
    parser.add_argument(
        "--resume-capsize",
        type=lambda p: Path(p).resolve(),
        help="with --boats, retest both clicks on a copy of a stopped --boats output",
    )
    parser.add_argument("--panel", action="store_true", help="check operator shore edits with --permissions")
    parser.add_argument(
        "--graphs",
        action="store_true",
        help="exercise private server timings and permission revocation with --permissions",
    )
    parser.add_argument(
        "--permissions",
        action="store_true",
        help="demote and restore the second operator on a disposable showcase",
    )
    parser.add_argument(
        "--showcase",
        type=Path,
        help="fresh generated CascadeCove.zip instead of the synthetic basin",
    )
    args = parser.parse_args()
    if args.lan and (
        not args.showcase or args.permissions or args.config or args.server
    ):
        parser.error("--lan requires --showcase and no dedicated-server flags")
    if not args.lan and not (args.config and args.server):
        parser.error("the dedicated test requires --server and --config")
    if args.swimmers and (args.showcase or args.lan or args.permissions or args.boats):
        parser.error("--swimmers requires a fresh dedicated test with no other scenarios")
    if args.dam_boat and (not args.showcase or args.lan or args.boats):
        parser.error("--dam-boat runs only with the dedicated --showcase gate test")
    if args.panel and not args.permissions:
        parser.error("--panel requires --permissions on a disposable showcase")
    if args.graphs and not args.permissions:
        parser.error("--graphs needs --permissions on a disposable showcase")
    if args.permissions and not args.showcase:
        parser.error("--permissions requires --showcase")
    if args.driver_crest and not (args.boats and args.showcase):
        parser.error("--driver-crest requires --boats with a fresh --showcase")
    if args.resume_capsize and (not args.boats or args.showcase):
        parser.error("--resume-capsize requires --boats and replaces --showcase")
    if args.boats and (
        not (args.showcase or args.resume_capsize) or args.lan or args.permissions
    ):
        parser.error("--boats requires a dedicated showcase or a stopped capsize trial")
    if args.recover_to_stock and (args.showcase or args.swimmers or args.boats):
        parser.error("--recover-to-stock requires a fresh dedicated server by itself")
    report = prepare(args)
    report["ok"] = False
    try:
        if args.lan:
            lan(args, report)
        elif args.recover_to_stock:
            from flow_recovery import displaced

            displaced(args, report, connected)
        elif args.swimmers:
            from flow_waders import pair

            with instance(args, "pair", "server"):
                with connected(args, "swim") as (host, guest):
                    pair(host, guest, report)
                with connected(args, "rejoin") as (host, guest):
                    pair(host, guest, report.setdefault("rejoin", {}), reload=True)
        elif args.boats:
            from flow_boats import exercise as boats

            boats(args, report, instance, connected)
        elif args.showcase:
            from flow_cove_server import exercise as visit

            visit(args, report, instance, connected)
        else:
            exercise(args, report)
        report["ok"] = True
    finally:
        (args.output / "results.json").write_text(
            json.dumps(report, indent=2) + "\n", encoding="utf8"
        )


if __name__ == "__main__":
    main()
