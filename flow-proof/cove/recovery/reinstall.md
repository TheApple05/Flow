# Playing the public download

[0.2.0-alpha.1](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.1) · Windows x64 · 1 January 2027 · [Checksums](public-0.2.0-alpha.1.json) · [Install, observations and stopped save](reinstall.json)

![Waterfall and pool from the public download](reinstall.png)

I used the public native `Flow.hmod` and `CascadeCove.zip` from the anonymous download check. In a separate launcher home I reused the stock nightly, its SDK, prebuilt game and compiler. There were no instances, native mod builds, Flow sources from a checkout or launcher accounts in that home. Launcher 0.2.151 created a new instance pinned to `nightly-2026-12-30-66610a2`. Its native build compiled the extracted mod in 62 seconds and selected it as the sole mod. The manifest reported a complete build and matched the release source digest.

This test used Horizon's command-line build and offscreen game controls. The first attempt to start the client failed before gameplay because Horizon had no run lease for the copied resources. I used the supported `--resources` argument with the already prepared 26.4.1 data from a separate stock export. This tests a fresh native mod build with existing game resources. A first-time account sign-in, fresh Minecraft resource preparation and the graphical launcher flow are separate checks.

## What happened in the world

I opened [the menu](reinstall-menu.png), checked the controls for Explore, Cinematic, Experiment, Benchmark, Developer and Water settings, then visited the pool. The camera faced the waterfall from `8.5 65 18.5` in clear weather at noon. A [closer look at the right bank](https://github.com/TheApple05/Flow/blob/fd712e699f66c319a891b14f17f89347a03fdb30/flow-proof/cove/river/tree.png) and a block survey on the following build confirmed that the dark oak at `14 67 7` rests on tuff. The client ran at 1024 × 576, capped at 24 FPS, with a seven-chunk view. These are gameplay checks only.

The waterfall added 53,985 small units across 61 steps between samples. Both samples reported zero error. After leaving the game the [independent reader](../../../tools/flow_water_check.py) counted 14,149,735 units in the stopped save at step 1,279. Starting storage of 13,070,336 plus 1,131,915 from the fall and 11,385,028 from the sea, less 11,437,544 returned to the sea, gives the same total.

The [gate check](../../../tools/flow_cove_run.py) sampled the blocks after each action. The two tanks use eighths of a block. Each row records downstream volume in the order open, close, reopen, close. The server and sampled blocks agreed on both totals after every action. The gate changed position and solids outside the gate remained intact.

| Site | Downstream | Total |
| --- | --- | ---: |
| Village dam | 147, 165, 650, 664 | 4,488 |
| Lab | 58, 65, 162, 163 | 800 |

See the [install guide](../../../FLOW-GUIDE.md) for the supported steps. The [portable worker interruption](../timings/README.md#portable-worker-stop) applies to the separate WebAssembly build.
