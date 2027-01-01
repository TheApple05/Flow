"""Summarize the five paired trials produced by flow_perf.py."""

import json
import statistics
import sys
from pathlib import Path

records = {}
conditions = set()
for filename in sys.argv[1:]:
    for row in Path(filename).read_text(encoding="utf-8").splitlines():
        value = json.loads(row)
        runs = records.setdefault(value["mode"], {})
        if value["run"] in runs:
            raise ValueError(f"duplicate {value['mode']} run {value['run']}")
        runs[value["run"]] = value
        conditions.add(
            (
                value.get("scenario", "gate"),
                value.get("quality", "auto"),
                value.get("world_sha256"),
                value.get("seconds_per_window"),
                json.dumps(value.get("graphics"), sort_keys=True),
            )
        )
if len(conditions) != 1 or set(records.get("stock", {})) != set(range(1, 6)):
    raise ValueError("require one setup with the same map and five stock trials")
scenario, quality, world, seconds, graphics = conditions.pop()
print(f"{scenario}  preset {quality}  map {world or 'generated'}")
if seconds is not None:
    print(f"{seconds} seconds per window")
for scene in ("clear", "storm") if scenario == "cove" else ("closed", "opening"):
    print(scene)
    for name, runs in records.items():
        if sorted(runs) != list(range(1, 6)):
            raise ValueError(f"{name} needs runs 1 through 5")
        print(name)
        if scene in ("opening", "storm") and all("memory" in r for r in runs.values()):
            for field in ("resident_bytes", "peak_bytes"):
                mib = [r["memory"][field] / 2**20 for r in runs.values()]
                print(
                    f"{field:16} mean {statistics.mean(mib):.1f} MiB "
                    f"range {min(mib):.1f}–{max(mib):.1f} MiB"
                )
        if (
            name != "stock"
            and len(
                {
                    (
                        r.get("loader"),
                        r.get("package_sha256"),
                        r.get("native_source"),
                        r.get("horizon"),
                    )
                    for r in runs.values()
                }
            )
            > 1
        ):
            raise ValueError("cannot combine different builds of " + name)
        for metric in ("avg_fps", "low_1pct_fps", "p99_ms", "max_ms", "tick_p95_ms"):
            if not all(
                metric in v[scene] for v in [*records["stock"].values(), *runs.values()]
            ):
                if metric == "tick_p95_ms":
                    print(
                        "p95 server tick time unavailable. Overall parity unverified."
                    )
                    continue
                raise ValueError("missing " + metric)
            items = [runs[i][scene][metric] for i in range(1, 6)]
            if any(records["stock"][i][scene][metric] <= 0 for i in range(1, 6)):
                print(
                    f"{metric}: stock value at or below resolution. Parity unverified."
                )
                continue
            diffs = [
                100 * (x / records["stock"][i][scene][metric] - 1)
                for i, x in enumerate(items, 1)
            ]
            mean = statistics.mean(diffs)
            # 95% two-sided Student t interval with four degrees of freedom.
            half = 2.776445 * statistics.stdev(diffs) / len(items) ** 0.5
            band = {"avg_fps": 1, "low_1pct_fps": 3, "p99_ms": 3, "tick_p95_ms": 3}.get(
                metric
            )
            label = ""
            if band and name != "stock":
                if abs(mean) + half <= band:
                    label = f" inside ±{band}%"
                elif abs(mean) - half > band:
                    label = (
                        " regression"
                        if (mean > 0) == metric.endswith("_ms")
                        else " improvement"
                    )
                else:
                    label = " inconclusive"
            print(
                f"{metric:12} {statistics.mean(items):8.3f} sd {statistics.stdev(items):6.3f}"
                f" worst {max(items) if metric.endswith('ms') else min(items):8.3f}"
                f" paired {mean:+.2f}% [{mean - half:+.2f}, {mean + half:+.2f}]{label}"
            )
