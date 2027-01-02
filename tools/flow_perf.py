"""Run one uncapped, disposable Horizon process per trial, in a quiet GPU lane."""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import time
from math import floor
from pathlib import Path

from flow_basin import Client, require, setup, sides, volume

ACTIVE = ("flow", "simulation", "geometry")
# A native baseline uses the identical camera and controls. Never install
# the candidate's portable package over a baseline instance.
COVE_ACTIVE = (*ACTIVE, "baseline")


def working_set(process):
    """Read the Windows client's current and high-water resident bytes."""
    import ctypes as ct
    from ctypes import wintypes as win

    class Counters(ct.Structure):
        _fields_ = [
            ("cb", win.DWORD),
            ("PageFaultCount", win.DWORD),
            ("PeakWorkingSetSize", ct.c_size_t),
            ("WorkingSetSize", ct.c_size_t),
            ("quotas_and_pagefile", ct.c_size_t * 6),
        ]

    counters = Counters()
    counters.cb = ct.sizeof(counters)
    read = ct.WinDLL("psapi", use_last_error=True).GetProcessMemoryInfo
    read.argtypes = (win.HANDLE, ct.POINTER(Counters), win.DWORD)
    read.restype = win.BOOL
    if not read(int(process._handle), ct.byref(counters), counters.cb):
        raise ct.WinError(ct.get_last_error())
    return {
        "resident_bytes": counters.WorkingSetSize,
        "peak_bytes": counters.PeakWorkingSetSize,
    }


def scene(c, mode):
    c.command("weather clear")
    if mode not in ("stock", "empty"):
        setup(c)
        if mode == "disabled":
            c.command("flow disable")
            c.command("flowstyle off")
        else:
            c.command("flowstyle smooth")
            c.command("flowstyle quality auto")
    else:
        c.command("gamemode spectator @s")
        c.call("wait", 5)
        c.command("tp @s 0.5 188 12.5")
        c.call("wait", 5)
        c.call("wait-for", "loaded", "--timeout", 45)
        for cmd in (
            "fill -6 179 -3 6 187 3 barrier",
            "fill -6 179 -3 6 179 3 bedrock",
            "fill -5 180 -2 5 187 2 air",
            "fill 0 180 -2 0 184 2 bedrock",
            "fill 0 185 -2 0 187 2 barrier",
        ):
            c.command(cmd)
        c.call("wait", 16)
    c.command("tp @s 0.5 185.0 7.5 180 32")
    c.call("key", "f1", "tap")
    c.command("fill -5 180 -2 -1 183 2 water")
    c.command("time set noon")
    c.call("wait", 60)
    require(c.call("state")["player"]["block_pos"] == [0, 185, 7], "camera mismatch")
    require(sides(volume(c.blocks())) == [800, 0], "initial tank mismatch")


def cove(c, mode, quality, *, lake=False):
    from flow_cove_run import status
    from flow_take import VIEWS

    position, target = VIEWS["lake" if lake else "curtain"]
    c.call("wait-for", "loaded", "--timeout", 55)
    for command in (
        "gamemode spectator @s",
        "weather clear 600",
        "time set noon",
        "tp @s " + " ".join(map(str, position)),
    ):
        c.command(command)
    c.call("wait", 8)
    c.call("look-at", *target)
    c.call("key", "f1", "tap")
    c.call("wait-for", "loaded", "--timeout", 55)
    if mode == "disabled":
        c.command("flow disable")
        c.command("flowstyle off")
    elif mode in COVE_ACTIVE:
        from flow_take import settings

        style = "off" if mode == "simulation" else "smooth"
        c.command("flowstyle " + style)
        c.command("flowstyle quality " + quality)
        if mode == "geometry":
            c.command("flowstyle effect optics false")
        require(
            settings(c) == (style, quality, mode != "geometry"),
            "wrong Cove presentation",
        )
    c.call("wait", 100)
    require(
        c.call("state")["player"]["block_pos"] == [floor(x) for x in position],
        "cove camera mismatch",
    )
    if mode == "disabled":
        from flow_review import feedback

        feedback(c, "surf", "paused")
    if mode in COVE_ACTIVE:
        start = status(c, travelling=lake)
        if not lake:
            require(start["impacts"] > 0, "no working curtain")
        return start
    return {}


def game_time(c):
    for line in c.command("time query gametime").get("chat", []):
        if match := re.search(r"game time is (\d+)", line):
            return int(match[1])
    return None


def server_times(c, start):
    """Read the integrated server's last 100 completed ticks after the frame timer."""
    lines = c.command("tick query").get("chat", [])
    end = game_time(c)
    ticks = None if start is None or end is None else end - start
    report = {"elapsed_game_ticks": ticks}
    for line in lines:
        values = re.findall(r"P(50|95|99):\s*(\d+(?:\.\d+)?)\s*ms", line)
        size = re.search(r"Sample:\s*(\d+)", line)
        if size and {p for p, _ in values} == {"50", "95", "99"}:
            report["tick_samples"] = int(size[1])
            # A short frame test must not count its warm-up as measured ticks.
            if ticks is not None and ticks >= 105 and int(size[1]) == 100:
                report.update({f"tick_p{p}_ms": float(v) for p, v in values})
            break
    return report


def timed(c, seconds, raw, folder, key):
    start = game_time(c)
    stats = c.call("bench", seconds, *(["raw"] if raw else []))
    ticks = server_times(c, start)
    result = {
        name: stats[name]
        for name in (
            "frames",
            "avg_fps",
            "low_1pct_fps",
            "max_ms",
            "p50_ms",
            "p95_ms",
            "p99_ms",
            "seconds",
        )
    }
    result.update(ticks)
    for name in ("cpu", "gpu", "input_age", "phases_avg_ms", "slow_phases_avg_ms"):
        if name in stats:
            result[name] = stats[name]
    if raw:
        data = {name: stats.get(name, []) for name in ("frame_ms", "cpu_ms", "gpu_ms")}
        require(len(data["frame_ms"]) == stats["frames"], "truncated frame series")
        with (folder / f"{key}.json").open("x", encoding="utf8") as out:
            json.dump(data, out, separators=(",", ":"), allow_nan=False)
    return result


def cpu_window(c):
    """Use a fresh client-side recording. Ignore stale status chat."""
    def query(command, fragment):
        marker = c.call("events", "--limit", 1)["last"]
        c.command(command)
        c.call("wait-for", "chat", fragment, "--since", marker, "--timeout", 8)
        return next(
            e["text"] for e in c.call("events", "--since", marker)["events"]
            if e["event"] == "chat" and fragment in e["text"]
        )

    query("flowstyle profile start", "Flow CPU recording 240")
    limit = time.monotonic() + 35
    while time.monotonic() < limit:
        c.call("wait", 10)
        line = query("flowstyle profile", "Flow CPU frames=")
        counts = re.search(r"frames=(\d+) held=(\d+) us/frame", line)
        require(counts, f"unreadable CPU profile {line}")
        if int(counts[1]) < 240:
            continue
        phases = {k: float(v) for k, v in re.findall(r"(\w+)=(\d+\.\d+)", line)}
        require(len(phases) == 11 and phases["grid"] > 0 and phases["submit"] > 0,
                f"incomplete CPU profile {line}")
        return dict(frames=int(counts[1]), held=int(counts[2]), mean_us=phases)
    raise TimeoutError("CPU profile did not finish")


def cpu_study(c, result):
    from flow_cove_run import discharge, status
    from flow_take import settings

    quality = result["quality"]
    for name in ("live", "frozen", "storm", "geometry", "realistic"):
        if name == "storm":
            c.command("weather rain 600")
            c.call("wait", 120)
        style = "realistic" if name == "realistic" else "smooth"
        c.command("flowstyle " + style)
        c.command("flowstyle effect optics " + str(name != "geometry").lower())
        require(settings(c) == (style, quality, name != "geometry"), "wrong profile style")
        c.call("wait", 15)
        if name == "frozen":
            c.command("tick freeze")
            c.call("wait", 15)
        try:
            before = status(c)
            series = [cpu_window(c) for _ in range(5)]
            after = status(c)
            if name == "frozen":
                require(before == after, "server moved during held profile")
            else:
                require(discharge(before, after) > 0, "water stalled during live profile")
            result[name] = dict(before=before, windows=series, after=after)
            print(name, series[0], flush=True)
        finally:
            if name == "frozen":
                c.command("tick unfreeze")
    c.command("flowstyle reset")


def trial(args, mode, run):
    folder = args.root / f"{run}-{mode}"
    folder.mkdir()
    game = folder / "game"
    game.mkdir()
    distance = 7 if args.lake else 4
    (game / "options.txt").write_text(
        f"maxFps:260\nenableVsync:false\nrenderDistance:{distance}\n"
    )
    sock = str(folder / "control.sock")
    wasm = args.wasm if mode == "disabled" or mode in ACTIVE else None
    exe = {
        "stock": args.stock,
        "baseline": args.baseline,
        "empty": args.control or args.mod,
    }.get(mode, args.stock if wasm else args.mod)
    if wasm:
        (game / "horizon-mods").mkdir()
        shutil.copyfile(wasm, game / "horizon-mods" / "Flow.hmod")
        (game / "horizon-mods.txt").write_text("mod.flow:true\n", encoding="utf8")
    result = {
        "run": run,
        "mode": mode,
        "scenario": "lake" if args.lake else "cove" if args.showcase else "gate",
        "render_distance": distance,
        "quality": args.quality,
        "seconds_per_window": args.seconds,
        "loader": "stock" if mode == "stock" else ("wasm" if wasm else "native"),
    }
    if wasm:
        result["package_sha256"] = hashlib.sha256(wasm.read_bytes()).hexdigest()
    if result["loader"] == "native":
        manifest = json.loads(
            (exe.parent / "native-mods.json").read_text(encoding="utf8")
        )
        require(
            not manifest.get("left_out") and not manifest.get("trial_build"),
            "unqualified client",
        )
        mods = manifest["mods"]
        require(
            len(mods) == 1
            and mods[0]["id"] == ("flow_control" if mode == "empty" else "flow"),
            "unexpected native mod set",
        )
        result["native_source"] = mods[0]["sha256"]
        result["horizon"] = manifest["horizon"]
    if args.showcase:
        from flow_cove_server import install

        result["world_sha256"] = install(args.showcase, game / "saves" / "Perf")
    terrain = [] if args.showcase else ["--test-terrain"]
    c = Client(args.ctl, sock)
    flags = getattr(subprocess, "CREATE_NO_WINDOW", 0) | getattr(
        subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0
    )
    with (folder / "client.log").open("w") as log:
        proc = subprocess.Popen(
            [
                exe,
                "--offscreen",
                "--width",
                "960",
                "--height",
                "540",
                "--control-socket",
                sock,
                "--no-pause",
                "--world",
                "Perf",
                "--creative",
                "--seed",
                "42",
                *terrain,
                "--game-dir",
                game,
                "--home",
                folder / "home",
                "--resources",
                args.resources,
                "--name",
                "FlowHost",
                "--render-distance",
                str(distance),
                "--no-experimental-warning",
            ],
            stdout=log,
            stderr=subprocess.STDOUT,
            cwd=folder,
            creationflags=flags,
            env=dict(os.environ, HORIZON_NO_AUDIO="1", HORIZON_TEST_LOOPBACK="1"),
        )
        try:
            deadline = time.monotonic() + 105
            while time.monotonic() < deadline and proc.poll() is None:
                if Path(sock).exists():
                    try:
                        if c.call("state").get("player"):
                            break
                    except RuntimeError:
                        pass
                time.sleep(0.5)
            else:
                raise RuntimeError(f"start failed in {folder.name}")
            result["startup_seconds"] = time.monotonic() - (deadline - 105)
            if args.showcase:
                result["before"] = cove(c, mode, args.quality, lake=args.lake)
                if args.lake:
                    from flow_take import VIEWS, view_clearance

                    result["position"], result["target"] = VIEWS["lake"]
                    result["eye_volume"] = view_clearance(c, result["position"])
                    if mode in COVE_ACTIVE:
                        from flow_boats import observer

                        result["terrain"] = observer(c, "flowstyle terrain", "inland=")
                    if not args.preview:
                        c.call("screenshot", folder / "scene.png")
                        c.call("wait", 20)
            else:
                scene(c, mode)
            renderer = c.call("status").get("renderer") or {}
            result["graphics"] = {
                key: renderer.get(key)
                for key in (
                    "gpu",
                    "driver",
                    "size",
                    "backend",
                    "msaa_samples",
                    "present_mode",
                    "resolution_scale",
                    "dynamic_resolution",
                )
            }
            require(renderer.get("size") == [960, 540], "unexpected render target")
            result["sections"] = renderer.get("drawn_sections")
            if args.profile:
                cpu_study(c, result)
                return result
            if args.preview:
                c.call("screenshot", folder / "scene.png")
                result["server_clock"] = game_time(c)
                result["server_query"] = server_times(c, None)
                return result
            for key in ("clear", "storm") if args.showcase else ("closed", "opening"):
                if key == "opening":
                    c.command("fill 0 180 -1 0 180 1 air")
                if key == "storm":
                    c.command("weather rain 600")
                    c.call("wait", 120)
                result[key] = timed(c, args.seconds, args.raw, folder, key)
            # Sample once after the second timer and tick query.
            if os.name == "nt":
                result["memory"] = working_set(proc)
            if args.showcase:
                if mode in COVE_ACTIVE:
                    from flow_cove_run import discharge, status

                    after = result["after"] = status(c, travelling=args.lake)
                    result["supplied_steps"] = discharge(result["before"], after)
                    # At the lake the distant Cove advances without local
                    # foam, new impact particles or streaming every frame.
                    fields = ("step", "feed") if args.lake else ("step", "impacts", "rain", "feed", "bytes")
                    for field in fields:
                        require(
                            after[field] > result["before"][field], "inactive " + field
                        )
                return result
            wet = volume(c.blocks())
            result["total"] = sum(wet.values())
            result["sides"] = sides(wet)
            require(result["sides"][1] > 0, "gate did not flow")
            if mode in ("flow", "baseline"):
                require(result["total"] == 800, "volume lost")
                result["status"] = c.status()
            return result
        finally:
            if proc.poll() is None:
                try:
                    c.call("quit")
                    proc.wait(timeout=30)
                except (RuntimeError, subprocess.TimeoutExpired):
                    proc.terminate()
                    proc.wait(timeout=15)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for field in ("stock", "mod", "ctl", "resources", "root"):
        p.add_argument("--" + field, required=True, type=lambda s: Path(s).resolve())
    p.add_argument("--seconds", type=int, default=6)
    p.add_argument("--start", type=int, default=1)
    p.add_argument("--count", type=int, default=1)
    p.add_argument(
        "--showcase", type=Path, help="install the pristine Cove in each new process"
    )
    p.add_argument(
        "--wasm", type=Path, help="test this portable package in the stock game"
    )
    p.add_argument(
        "--raw", action="store_true", help="save all available frame, CPU and GPU times"
    )
    p.add_argument(
        "--preview", action="store_true", help="take one setup image, without timing"
    )
    p.add_argument(
        "--quality",
        choices=["auto", "potato", "low", "balanced", "high", "cinematic"],
        default="auto",
    )
    p.add_argument(
        "--empty", action="store_true", help="measure a control mod without listeners"
    )
    p.add_argument(
        "--control",
        type=lambda s: Path(s).resolve(),
        help="include the empty flow_control client in every rotation",
    )
    p.add_argument(
        "--baseline",
        type=lambda s: Path(s).resolve(),
        help="include an earlier native Flow client in every rotation",
    )
    p.add_argument(
        "--single", choices=["disabled", "stock", *ACTIVE], help="test one condition"
    )
    p.add_argument(
        "--split",
        action="store_true",
        help="include simulation with stock graphics and with unshaded geometry in each Cove rotation",
    )
    p.add_argument("--profile", action="store_true", help="separate CPU phase study on one native Flow install")
    p.add_argument("--lake", action="store_true", help="use the Mirror Lake travel view at seven chunks")
    args = p.parse_args()
    if args.lake and (not args.showcase or args.profile):
        p.error("--lake needs --showcase and cannot run the waterfall CPU profile")
    if args.profile and (args.single != "flow" or not args.showcase or args.preview or args.raw or args.wasm):
        p.error("profile requires --showcase and --single flow without raw, preview or WASM")
    if (args.single in ("geometry", "simulation") or args.split) and not args.showcase:
        p.error("the additional presentation controls require --showcase")
    if args.split and (args.empty or args.single):
        p.error("use --split only with a complete rotation")
    if args.quality != "auto" and not args.showcase:
        p.error("use --showcase to qualify a specific Cove preset")
    if args.empty and args.wasm or args.empty and args.single:
        p.error("empty runs require the isolated no-listener native build")
    if (args.control or args.baseline) and (args.empty or args.single):
        p.error("use --control and --baseline only with a full rotation")
    if args.baseline and args.showcase:
        if args.wasm:
            p.error("a Cove baseline requires two native clients on one runtime")

        def revisions(exe):
            path = exe.parent / "native-mods.json"
            manifest = json.loads(path.read_text(encoding="utf8"))
            mods = manifest.get("mods", [])
            if len(mods) != 1 or mods[0].get("id") != "flow":
                p.error("both Cove clients must contain Flow alone")
            return manifest["horizon"], mods[0]["sha256"]

        runtime, candidate = revisions(args.mod)
        earlier, baseline = revisions(args.baseline)
        if runtime != earlier or baseline == candidate:
            p.error("use distinct Flow builds on the same Horizon runtime")
    if not 1 <= args.seconds <= 45 or args.count < 1 or args.start < 1:
        p.error("use positive run numbers and 1 to 45 seconds per scene")
    args.root.mkdir(exist_ok=True)
    order = ["empty"] if args.empty else ["stock", "disabled", "flow"]
    if args.control:
        order.insert(1, "empty")
    if args.split:
        order.extend(["simulation", "geometry"])
    if args.baseline:
        order.append("baseline")
    if args.single:
        order = [args.single]
    for run in range(args.start, args.start + args.count):
        i = (run - 1) % len(order)
        for mode in order[i:] + order[:i]:
            result = trial(args, mode, run)
            if args.profile or args.preview:
                label = "profile" if args.profile else "preview"
                (args.root / f"{run}-{mode}" / (label + ".json")).write_text(
                    json.dumps(result, indent=2) + "\n", encoding="utf8"
                )
                print(run, mode, label, "only", flush=True)
                continue
            with (args.root / "summary.jsonl").open("a", encoding="utf-8") as f:
                print(json.dumps(result), file=f)
            keys = ("clear", "storm") if args.showcase else ("closed", "opening")
            print(
                run, mode, *(round(result[k]["avg_fps"], 1) for k in keys), flush=True
            )
            if (args.root / "stop").exists():
                return


if __name__ == "__main__":
    main()
