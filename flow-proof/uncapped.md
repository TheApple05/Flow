# Uncapped performance

**The zero-loss target failed on this scene.** [Raw samples](alpha2-uncapped.jsonl) · [Driver](../tools/flow_perf.py) · [Report generator](../tools/flow_report.py) · [Criteria](performance.md)

The mod is the publicly released alpha 2, commit `bdc937fb9f1c56653301c9f7257956afba901e05`. Both launcher versions use nightly 66610a2. The stock distribution and native SDK can have different compilation settings.

| Scene | Mode | Mean FPS ± sample SD | Mean 1% low | Mean p99 ms | Worst frame ms |
| --- | --- | ---: | ---: | ---: | ---: |
| Closed | Stock | 3,423 ± 68 | 1,050 | 0.650 | 4.70 |
| Closed | Disabled | 2,595 ± 144 | 756 | 0.981 | 11.13 |
| Closed | Flow | 2,487 ± 101 | 764 | 0.982 | 5.95 |
| Gate opening | Stock | 3,410 ± 161 | 1,034 | 0.663 | 10.73 |
| Gate opening | Disabled | 2,595 ± 83 | 806 | 0.872 | 8.02 |
| Gate opening | Flow | 2,540 ± 97 | 797 | 0.937 | 6.98 |

Compared with stock, paired changes in average FPS were −27.37% closed (95% t interval −29.97 to −24.76%) and −25.47% opening (−28.38 to −22.55%). The installed but disabled runs averaged −24.17% and −23.80%. Much of the difference remains with both simulation and local effects switched off. These offscreen throughputs describe one light workload. They do not predict the same percentages or FPS in a full world.

Five fresh processes per mode, rotating order, 960×540 Vulkan, 4 chunks, seed 42, 4 logical processors, offscreen RTX 3090, frame limit 260 (unlimited) and VSync off. Each process measured six seconds closed and six opening. All modes began with 800 eighths. Flow retained 800 in every trial. The stock and disabled block levels summed to 911 in each opening sample. The water diverges as intended, so the open-gate workload includes both fluid behavior and renderer cost. The closed tank is the cleaner comparison. Results do not establish server tick latency, traffic or memory equivalence.

Run on Windows with prepared local Horizon resources, using separate disposable game folders. The parent process had below-normal priority and processor affinity mask 60. Use the same affinity for all trials. Run `python tools/flow_perf.py --stock BASE_EXE --mod NATIVE_EXE --ctl HORIZON_CTL --resources RESOURCES --root NEW_DIRECTORY --count 5` then `python tools/flow_report.py NEW_DIRECTORY/summary.jsonl`. Stop at a safe boundary by creating a file named `stop` inside the output directory.
