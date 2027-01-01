# The river and the rock shelf

[Flow 0.2.0-alpha.2](https://github.com/TheApple05/Flow/tree/97cbad27ca27c46d79d39e2ad0551eded29a0eaf/flow) · [Official nightly](https://github.com/horizon-rust/horizon/commit/b7fad5b4222906033b3a3621924169e9256b1eee) · [Test tools](https://github.com/TheApple05/Flow/tree/f679b42ea21c7cd1e5d9b1d7f413b35ef55d855d/tools) · [Client results](client.json) · [Dedicated results](dedicated.json)

On 1 January 2027 I tested the native Windows development package on the public 0.2.0-alpha.1 [Cascade Cove world](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.1/CascadeCove.zip). The stock launcher built the client and server with the same Flow digest. The offscreen client used 1024 × 576 at 24 FPS and a seven-chunk view. These tests cover appearance, controls and water balance. They do not measure uncapped performance.

## Looking up through the pool

[Before](../native/below.png) · [After](below.png)

![Seagrass and the underside of the waves](below.png)

From `2.5 59 17.5`, looking at `0 63 3`, the blades are visible and the old blue water cubes no longer surround the three foreground plants. Both shots use Smooth at noon. Wave phase and engine revisions differ. The hard patches under the waves still need work. Looking out to sea, the [reflective pool meets a flat blue band](outlet.png). Keep those two cameras in the next comparison.

The dark oak on the right bank appeared suspended in the [first public download check](https://github.com/TheApple05/Flow/blob/1e4798d79f3940591b24c09c55dc02a5e96cdd63/flow-proof/cove/recovery/reinstall.png). The [closer view](tree.png) and block survey show its trunk at `14 67 7` directly on tuff. Stone supports the tuff below.

## Putting a shelf in the waterfall

I filled 198 empty cells between `-5 124 -10` and `5 125 -2` with stone on a disposable copy. The impact moved from the pool to the [top of the shelf](shelf.png). At step 679 Flow counted 92,346 units on ledges. I removed only the new stone. The main impact returned to the pool and the gauge above the removed stone stopped detecting managed water. The thin, separated streams at the edges still look too uniform.

At step 1,883 the independent save reader found 14,031,189 units in the grid, 86,375 in flight and 1,397 on ledges. These sum to 14,118,961. Starting storage plus the waterfall and ocean inflow, less outflow, matches that number exactly. The other ledges remained in the count. This exercise does not imply every film drained.

## Controls

I changed Smooth to Realistic, switched caustics off, exported the preset, reset and imported it. Both values returned. In [Horizon Mod Settings](options.png) I changed the Auto target from 60 to 130, detail radius from 0 to 8 and biome color from on to off. All three values persisted after closing and reopening the panel. The settings screen pauses the world. The test reads widgets while paused and resumes game tick checks after closing it.

## Two clients and a dedicated server

The two independent block reads matched after all eight gate changes, including when the players traded control.

| Site | Open | Close | Reopen | Close again | Total eighths |
| --- | ---: | ---: | ---: | ---: | ---: |
| Village | 165 | 182 | 679 | 693 | 4,488 |
| Lab | 65 | 72 | 165 | 166 | 800 |

The table shows downstream eighths. On reconnect and restart the paired checks found distant simulation steps and a reunion. Both observers identified 109,724 units of freshwater in 63 cells of a raised tray after restart and zero after drainage. The server rejected the demoted guest's control attempt. The guest could still select Voxel locally and resumed control after promotion. See [the runner](../../../tools/flow_cove_server.py) for the separate tray and permission procedures.

The first boat run halted because the headless clients had a hull packet and zero rendered frames. The [corrected launch path](https://github.com/TheApple05/Flow/commit/4ec21a06f159988119afbe3116a113f3e372ced1) renders both clients for the boat test. The paired gate test covers no boat motion.
