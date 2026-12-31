"""Summarize the five paired trials produced by flow_perf.py."""
import json
import statistics
import sys
from pathlib import Path

records = {}
for filename in sys.argv[1:]:
    for row in Path(filename).read_text(encoding="utf-8").splitlines():
        value = json.loads(row)
        records.setdefault(value["mode"], {})[value["run"]] = value
for scene in ("closed", "opening"):
    print(scene)
    for name, runs in records.items():
        if sorted(runs) != list(range(1, 6)):
            raise ValueError(f"{name} needs runs 1 through 5")
        print(name)
        if scene == "opening" and all("memory" in r for r in runs.values()):
            for field in ("resident_bytes", "peak_bytes"):
                mib = [r["memory"][field] / 2**20 for r in runs.values()]
                print(f"{field:16} mean {statistics.mean(mib):.1f} MiB "
                      f"range {min(mib):.1f}–{max(mib):.1f} MiB")
        for metric in ("avg_fps", "low_1pct_fps", "p99_ms", "max_ms"):
            items = [runs[i][scene][metric] for i in range(1, 6)]
            diffs = [100 * (x / records["stock"][i][scene][metric] - 1)
                     for i, x in enumerate(items, 1)]
            mean = statistics.mean(diffs)
            # 95% two-sided Student t interval with four degrees of freedom.
            half = 2.776445 * statistics.stdev(diffs) / len(items)**0.5
            print(f"{metric:12} {statistics.mean(items):8.3f} sd {statistics.stdev(items):6.3f}"
                  f" worst {max(items) if metric.endswith('ms') else min(items):8.3f}"
                  f" paired {mean:+.2f}% [{mean-half:+.2f}, {mean+half:+.2f}]")
