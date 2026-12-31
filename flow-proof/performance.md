# Performance protocol

[Uncapped results and limitations](uncapped.md)

Use the same Horizon release, Vulkan device, resolution, graphics settings, seed 42, test terrain, noon, clear weather, view distance 4 and fixed spectator view in separate disposable worlds. Close other builds, clients and captures. Run `python tools/flow_capture.py --ctl PATH --socket SOCKET --mode stock --out NEW_DIRECTORY --disposable` and repeat with `disabled` and `flow`. Start each instance in creative with commands enabled and an offscreen 960 × 540 viewport. Only use `--prepared` for the identical prebuilt filled tank with HUD hidden. The first public alpha run used this option. The tool overwrites the coordinates in the [guide](../FLOW-GUIDE.md).

Three consecutive four-second frame summaries before opening the dam are a screening test. Check the raw samples for limiting factors and compare 1% lows, p99 and the worst frame. The capture at four samples per second follows the timing test and does not contribute to it. Captured motion uses the same gate timing for both games. Only Flow has a protected spring after 37 seconds.

For acceptance, use uncapped repeated runs with the order rotated, at least five fresh runs of each scene and mode per device, and matched inputs. Flag a difference over 1% in average FPS or over 3% in 1% lows, p99 frame time or p95 server tick time. Require confidence intervals for paired differences within the corresponding bands to establish equivalence. A frame cap, a missed water event, missing measurements or unresolved variance makes parity inconclusive. Check peak memory, traffic, interaction latency, total volume and rendered quality too. A closed-tank screen cannot establish performance under load or on other devices.

## Alpha 1 screening results

[Raw summaries](closed-tank.json) · [Captured comparison](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.1/comparison.mp4)

Windows RTX 3090, unmodified Horizon 66610a2, packaged Flow cf556b9ff2. The 120 FPS ceiling obscures relative throughput. These are the medians of three contiguous samples per mode. The last column takes the worst frame across all three.

| Closed tank | Average FPS | 1% low FPS | Worst frame (ms) |
| --- | ---: | ---: | ---: |
| Stock | 120.00 | 107.00 | 9.64 |
| Flow and local style off | 120.00 | 108.74 | 9.39 |
| Flow enabled | 120.01 | 107.53 | 9.76 |

The FPS comparison is inconclusive. Neither server cost nor stress behavior is established. During the later gate capture, stock and disabled modes both retained 800 units on the left while water spread to the right and receded. Flow held 400 left, 24 in the open gate and 376 right. After closure it held 422 and 378. The spring added 60 on the left. These are block levels read from the game, independent of the server counter. Only the Flow run enables the spring at 37 seconds.
