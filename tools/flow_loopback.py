"""Run the multiplayer water tests on a fresh, loopback-only local server.

Pass an existing isolated test server's configuration directory with eula.txt,
ops.json and whitelist.json for the two offline test players. No live world,
credentials or resource files are copied. The output directory must be new.
Use only an export and client you trust. Both run native code on this computer.
"""

import argparse
import json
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


def prepare(args):
    for directory in (args.server.parent, args.client.parent):
        manifest = json.loads((directory / "native-mods.json").read_text())
        b.require(
            not manifest["left_out"] and not manifest["trial_build"],
            "incomplete native build",
        )
        b.require([m["id"] for m in manifest["mods"]] == ["flow"], "expected only Flow")
        identity = (manifest["horizon"], manifest["mods"][0]["sha256"])
        if directory == args.server.parent:
            server_id = identity
        b.require(
            server_id == identity, "client and server must use the same Flow package"
        )
    with socket.socket() as probe:
        probe.bind((HOST, args.port))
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
    return {"horizon": server_id[0], "mod_source": server_id[1]}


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
def instance(args, label, kind):
    server = kind == "server"
    directory = args.output / ("session" if server else kind)
    directory.mkdir(exist_ok=True)
    logfile = args.output / f"{label}-{kind}.log"
    endpoint = str(args.output / f"{kind}-{label}.sock")
    control = b.Client(args.ctl, endpoint)
    if server:
        cmd = [
            args.server,
            "--resources",
            args.server.parent / ".local/horizon-client/26.4.1",
        ]
    else:
        cmd = [
            args.client,
            "--headless",
            "--control-socket",
            endpoint,
            "--server",
            f"{HOST}:{args.port}",
            "--name",
            kind,
            "--resources",
            args.resources,
            "--render-distance",
            "3",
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
    with (
        instance(args, label, PLAYERS[0]) as host,
        instance(args, label, PLAYERS[1]) as guest,
    ):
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("server", "client", "ctl", "resources", "config", "output"):
        parser.add_argument("--" + key, required=True, type=lambda p: Path(p).resolve())
    parser.add_argument("--port", type=int, default=46429)
    parser.add_argument(
        "--showcase",
        type=Path,
        help="fresh generated CascadeCove.zip instead of the synthetic basin",
    )
    args = parser.parse_args()
    report = prepare(args)
    try:
        if args.showcase:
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
