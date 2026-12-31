"""Run one uncapped, disposable Horizon process per trial, in a quiet GPU lane."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time

from flow_basin import Client, require, setup, sides, volume


def working_set(process):
    """Read the Windows client's current and high-water resident bytes."""
    import ctypes as ct
    from ctypes import wintypes as win

    class Counters(ct.Structure):
        _fields_ = [("cb", win.DWORD), ("PageFaultCount", win.DWORD),
                    ("PeakWorkingSetSize", ct.c_size_t), ("WorkingSetSize", ct.c_size_t),
                    ("quotas_and_pagefile", ct.c_size_t * 6)]

    counters = Counters()
    counters.cb = ct.sizeof(counters)
    read = ct.WinDLL("psapi", use_last_error=True).GetProcessMemoryInfo
    read.argtypes = (win.HANDLE, ct.POINTER(Counters), win.DWORD)
    read.restype = win.BOOL
    if not read(int(process._handle), ct.byref(counters), counters.cb):
        raise ct.WinError(ct.get_last_error())
    return {"resident_bytes": counters.WorkingSetSize, "peak_bytes": counters.PeakWorkingSetSize}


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
        for cmd in ("fill -6 179 -3 6 187 3 barrier", "fill -6 179 -3 6 179 3 bedrock",
                    "fill -5 180 -2 5 187 2 air", "fill 0 180 -2 0 184 2 bedrock",
                    "fill 0 185 -2 0 187 2 barrier"):
            c.command(cmd)
        c.call("wait", 16)
    c.command("tp @s 0.5 185.0 7.5 180 32")
    c.call("key", "f1", "tap")
    c.command("fill -5 180 -2 -1 183 2 water")
    c.command("time set noon")
    c.call("wait", 60)
    require(c.call("state")["player"]["block_pos"] == [0, 185, 7], "camera mismatch")
    require(sides(volume(c.blocks())) == [800, 0], "initial tank mismatch")


def trial(args, mode, run):
    folder = args.root / f"{run}-{mode}"
    folder.mkdir()
    game = folder / "game"
    game.mkdir()
    (game / "options.txt").write_text("maxFps:260\nenableVsync:false\nrenderDistance:4\n")
    sock = str(folder / "control.sock")
    exe = args.stock if mode == "stock" else args.mod
    c = Client(args.ctl, sock)
    flags = getattr(subprocess, "CREATE_NO_WINDOW", 0) | getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0)
    with (folder / "client.log").open("w") as log:
        proc = subprocess.Popen([exe, "--offscreen", "--width", "960", "--height", "540",
                                 "--control-socket", sock, "--no-pause", "--world", "Perf",
                                 "--creative", "--seed", "42", "--test-terrain", "--game-dir", game,
                                 "--home", folder / "home", "--resources", args.resources,
                                 "--name", "FlowHost", "--render-distance", "4", "--no-experimental-warning"],
                                stdout=log, stderr=subprocess.STDOUT, cwd=folder,
                                creationflags=flags, env=dict(os.environ, HORIZON_NO_AUDIO="1",
                                                             HORIZON_TEST_LOOPBACK="1"))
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
            scene(c, mode)
            if run == 1:
                c.call("screenshot", folder / "scene.png")
                c.call("wait", 10)
            result = {"run": run, "mode": mode}
            for key in ("closed", "opening"):
                if key == "opening":
                    c.command("fill 0 180 -1 0 180 1 air")
                stats = c.call("bench", args.seconds)
                result[key] = {k: stats[k] for k in ("frames", "avg_fps", "low_1pct_fps",
                                                     "max_ms", "p50_ms", "p95_ms", "p99_ms", "seconds")}
            # Sample once after both timers stop, before more controller traffic.
            if os.name == "nt":
                result["memory"] = working_set(proc)
            wet = volume(c.blocks())
            result["total"] = sum(wet.values())
            result["sides"] = sides(wet)
            require(result["sides"][1] > 0, "gate did not flow")
            if mode == "flow":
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
    p.add_argument("--empty", action="store_true", help="measure a control mod without listeners")
    p.add_argument("--single", choices=["disabled","flow","stock"], help="test one condition")
    args = p.parse_args()
    args.root.mkdir(exist_ok=True)
    order = ["empty"] if args.empty else ["stock", "disabled", "flow"]
    if args.single:
        order = [args.single]
    for run in range(args.start, args.start + args.count):
        i = (run - 1) % len(order)
        for mode in order[i:] + order[:i]:
            result = trial(args, mode, run)
            with (args.root / "summary.jsonl").open("a", encoding="utf-8") as f:
                print(json.dumps(result), file=f)
            print(run, mode, round(result["closed"]["avg_fps"], 1),
                  round(result["opening"]["avg_fps"], 1), result["total"], flush=True)
            if (args.root / "stop").exists():
                return


if __name__ == "__main__":
    main()
