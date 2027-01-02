# Cascade Cove · alpha.52

[Source](https://github.com/TheApple05/Flow/tree/ca19ada4abd9c0546f525611860ccf09c46280d8/flow) · [Tests](unit.txt) · [Earlier alpha.50 captures](../alpha50/README.md) · [Roadmap](../../../FLOW-ROADMAP.md)

Three questions guide this build. Can a dam turn a boat as well as carry it? Can a passenger sit inside an upright hull without the water surface cutting through the seat? Can a swimmer see a softer transition at the waterline, without the violet squares under the cliffs?

## Reproducing the build

The candidate is `ca19ada4abd9c0546f525611860ccf09c46280d8`, including the [shared edge correction](https://github.com/TheApple05/Flow/commit/7f8d25816f8c2842bee39e5b22b9582e22081628). Its `flow/` tree is `16ba338d576685db503f20f66671b8ab15fc8818`. Use [the rebuild instructions](../../../FLOW-GUIDE.md#rebuild) with [SDK 66610a2](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186). The gameplay comparison uses Windows x86-64 and unmodified Horizon 26.4.1 [0632bb9](https://github.com/horizon-rust/horizon/tree/0632bb989214233e82dcd837950a521c15d97d02). [Newer upstream changes](../upstream.md) are tracked separately.

| Revision | Regular tests | What happened |
| --- | ---: | --- |
| [fda7e18](https://github.com/TheApple05/Flow/commit/fda7e1880c7bea8d844ac0a6204dc33e38a0c038) | 297 passed, 1 failed | All four [current tests](unit.txt#L55-L58) passed. A hull contact test found different heights at a shared edge. |
| [ca19ada](https://github.com/TheApple05/Flow/commit/ca19ada4abd9c0546f525611860ccf09c46280d8) | 299 passed | The [seam](unit.txt#L153) and [grains](unit.txt#L121) passed. The separate mesh timing test was skipped in both runs. |

The first fixture assigned heights 3.17 and 3.20 to the same corner. The corrected test evaluates both tiles on one sloping plane, checks both shared endpoints and compares 17 samples along the edge for each of three directions of lean. The tolerance is still 0.00001 blocks. The grain test checks wet boundaries and motion on a new water update. A second render of the same update must leave positions unchanged. The [composed shoreline shader](../../../tools/flow_shaders.py) also compiled to SPIR-V with Naga.

## Archive checks

The [package comparison](packages.json) checks each archive’s file list and compares the packaged sources and assets with the build inputs after normalizing line endings. It also parses the generated metadata. Both native libraries compiled. The [gameplay mod](check.json) includes 82 source and asset files, the API layouts and the usage record. [Visuals](visuals.json) contains 23 files prepared by [the client-only generator](../../../tools/flow_visuals.py) and the usage record. Visuals leaves the server and its water alone.

| Archive | Bytes | SHA-256 |
| --- | ---: | --- |
| Flow | 450,872 | `5cdc30a7db41ecfcb70e32a7b1508b328337073ac1826de51a8115823c7b4f16` |
| Flow Visuals | 139,343 | `372d0b6c60b42f7b5569f755ed7962b098be08b00f0571c36e68585370455d7d` |

The two native archives are unsigned and have the same mod ID. Install only one in an instance. This candidate is still being tested. Use the [alpha.50 release](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.50) for the published download.

## Standalone installation

The launcher built [one client and a dedicated server](install.json) from a fresh extraction of `Flow.hmod` in separate directories. The prebuilt Horizon game was reused. The launcher reported 70 seconds for the client and 88 seconds for the server. Both records listed only Flow `0.2.0-alpha.52` with installed source SHA-256 `5102179751ac4f3fd06b4eff0118f84fd5af4a9411b4c95b92cc1e8aaafbbbbf`. Neither was a trial build and neither left out a mod. The source hash identifies the launcher input. Use the archive checksum above to check the file itself.

The gameplay tests use copies of the [published Cove](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/CascadeCove.zip), SHA-256 `823b1f4b1ef1d5f8a90d4d09480cfb1bcedaf720e39be144a4bfc0600748a196`. This keeps the terrain and the starting water the same as alpha.50.

## Crossing the inlet

[Alpha.50 measurements](../alpha50/coast.json) · [Alpha.52 measurements](coast.json) · [Camera and scan code](https://github.com/TheApple05/Flow/blob/ca19ada4abd9c0546f525611860ccf09c46280d8/tools/flow_coast_views.py)

We ran `--offshore --transect --window-particles` on the freshly installed client. Both runs used the same public world, high quality, 1,024 × 576 viewport, 70° field of view and 12 combinations of camera height and style. Both paused at server step 480 on client packet 478. The wall was placed and removed on slightly different ticks. Alpha.50 had 13,949,745 stored units and alpha.52 had 13,954,805. This comparison matches the camera and incident wave phase. It cannot isolate every pixel to a shader change.

The table counts rows or columns where mean RGB changed by at least 32 out of 255 across four pixels. The median is the largest such change per scan line, including those below the threshold. The high camera follows the previous edge of the white reflection through 88 rows. The underwater camera scans 316 columns inside the channel. The same functions measured both sets of captures.

| View | Alpha.50 | Alpha.52 | Median before → after |
| --- | ---: | ---: | ---: |
| Smooth, looking across the inlet | [88/88](previous-plane-high-smooth.png) | [0/88](plane-high-smooth.png) | 73.33 → 12.33 |
| Realistic, looking across the inlet | [88/88](../alpha50/plane-high-realistic.png) | [1/88](plane-high-realistic.png) | 77.33 → 12.00 |
| Smooth, looking under the swell | [316/316](previous-plane-under-smooth.png) | [10/316](plane-under-smooth.png) | 72.67 → 30.33 |
| Realistic, looking under the swell | [316/316](../alpha50/plane-under-realistic.png) | [2/316](plane-under-realistic.png) | 69.00 → 26.67 |

| Above the inlet in alpha.50 | Same view in alpha.52 |
| --- | --- |
| ![Bright wedge on either side of the channel](../alpha50/plane-high-realistic.png) | ![Reflection fades toward the incoming swell](plane-high-realistic.png) |
| ![Dark water below the swell](../alpha50/plane-under-realistic.png) | ![A brighter water column, still with a visible boundary](plane-under-realistic.png) |

The old wedge fades toward the crest. The water below still changes abruptly along the underside, especially on the left. The [level camera](plane-level-realistic.png) and [camera near the lip](plane-lip-smooth.png) show facets and a few violet particles farther offshore. The [geometry diagnostic above](plane-high-geometry.png) and [below](plane-under-geometry.png) still show high contrast. Smoothing the light has not removed a geometric boundary.

The [incoming swell](offshore-swell.png) used 336 offshore quads. A wall stopped that draw. [Removing the wall](offshore-reopened.png) restored all 336. Turning the tide off brought it back to zero. The feed resumed after the pause. At step 851 the independent save reader counted 13,499,889 units on the ground and 94,100 airborne, matching the 13,593,989 stored after accounting for the spring and ocean exchange.

### The cliff window

| All | Minimal | All restored |
| --- | --- | --- |
| ![All particles](window-all.png) | ![Minimal particles](window-minimal.png) | ![All particles restored](window-restored.png) |
| 5 visible grains | 0 | 3 visible grains |

The [earlier live window](../alpha50/README.md#violet-squares-below-the-surface) had 461, 0 and 325 pixels in the violet range. The three new frames had zero each. The game continued to run during these shots. The number of random particles, the waves and the lighting vary. The three counts measure the cliff window only. The camera at the outer end of the inlet looks beyond the local particle volume.

## Through the sluice

[Server and client measurements](dam.json) · [First opening](sluice-1-near.png) · [Fourth change](sluice-4-near.png) · [Obstructed far bank](sluice-1-far.png)

**Passed on the dedicated server.** Two clients watched the sluice operate four times. Both matched the server each time. The downstream readings were 165, 248, 722 and 792 eighths. The dam survey retained 4,488 eighths and the separate tank retained 800. The sampled solid blocks outside the gate plane were unchanged. The test also checked a guest's permissions, the graphs and the panel.

A chest boat started on gravel at (−96.5, 66, 18.5). Its X position advanced 7.8125 blocks to −88.6875 and the heading changed 2.605 degrees. After the boat drifted farther along Z, the reconnect and server restart samples agreed at (−88.6875, 65.1511, 26.2181) with a yaw of −1.278 degrees. Three return trips included 126 distant steps. These observations establish motion and persistence for this run. They do not establish a fixed drift per gate cycle. A roof blocked the guest camera. The near view includes chat. Neither frame proves a clear view from both banks.

## Losing the passenger

[Two-client record](hull.json) · [Swamped](flooded.png) · [Floating again](afloat.png) · [Overturned](inverted.png) · [Righting click](attempt-click.png) · [Boarding click](boarding-click.png) · [One rider](righted.png) · [After the wait](seated.png)

**Failed after boarding.** With the chest half full, the first crossing left 3,072 units of water aboard and one passenger. The 13,454,012 units in the ledger, including the hull water, survived a restart. Switching flooding off returned that water without changing the total. The empty hull then rose from Y 60.0117 to 62.6878 without help. Both clients saw the next capsize at 180 degrees. The upside-down boat had no passenger and refused a forced mount.

The first empty-hand click righted the boat. The next seated the player at a measured hull Y of 62.4694 with a 255 mm draft estimate, three degrees of roll and zero water aboard. After the wait and observer move the upright hull was at Y 60.6455. The local gauge reported a surface at 63.147. The passenger count fell from one to zero with one degree of roll, no recovery in progress and no water aboard. The boat sank 1.824 blocks between those samples. Its final position was 2.501 blocks below the surface. The stills alone cannot distinguish a movement problem from a drawing problem. The position and rider readings confirm a gameplay failure. Keep this build out of releases until an upright boat carries a rider through the handoff.

## A second berth

[Second two-client run](trace.json) · [Seated](seated-clear.png) · [After steering](rowing.png) · [Instrumented test](https://github.com/TheApple05/Flow/blob/f0c215444f593cf8266f95ce803e2bee53bbe354/tools/flow_boats.py)

The same installed alpha.52 pair finished the full capsize and recovery at a different berth. The boat settled near (1.365, 62.523, 14.469) with one rider. All seven observations found no water block at the rail's Y of 63 in the driver's copy of the world. The middle cell at Y 62 held six eighths. Eight neighbors held eight each. Forward and right input moved the boat 5.175 blocks and turned it 59.377 degrees with the rider aboard. The balance after two waves was 13,566,495 units with zero error.

The earlier failed recovery was near Z 11.63. Its driver's water blocks were not recorded. The difference between the runs leaves the sinking problem open. The new `--driver-crest` check places a loaded boat at that earlier berth and adds a measured disc of water through Flow. Compare the same input before and after a change. Each observation reads the server position then the driver's local blocks. They are close in time but not atomic.

## A measured pulse near the ledge

[Trace](driver-crest.json) · [After the pulse](driver-crest.png) · [Test code](https://github.com/TheApple05/Flow/blob/bff71a9bb9c75855761f23baa686ab35dd7229f3/tools/flow_boats.py#L271-L329)

**The control failed with zero balance error.** Launch `tools/flow_loopback.py` with `--boats --driver-crest --showcase CascadeCove.zip` and the same isolated server and two clients. This shorter check tests driving only. It uses a command to seat the test player. The separate capsize run uses ordinary clicks to right and board the boat.

On a fresh Cove, the half-loaded hull started near (1.633, 62.85, 11.627). The brush added 1,280 units to each of 49 columns. Water in the ledger rose from 13,141,137 to 13,203,857 units. The boat moved even with Flow currents disabled. The driver gave no steering input during these readings.

| Sample | Boat X | Boat Y | Boat Z | Driver's view of the surface |
| ---: | ---: | ---: | ---: | --- |
| Before the pulse | 1.372 | 62.520 | 10.663 | No water block at Y 63 |
| Fourth after | 0.007 | 62.477 | 9.688 | Three cells with 6 eighths and one with 8 at Y 62 |
| Fifth after | −0.293 | 62.000 | 9.688 | Same four levels, highest contact 0.326 above the rail |
| Last | −0.312 | 62.000 | 9.688 | Rail still submerged |

The final operator reading had zero riders, an empty bilge and one degree of roll. No sampled column contained water at Y 63. The fall therefore cannot be attributed to a measured crest in the upper layer. A change of support at the ledge and transient water between samples are both possible. The two clients are sampled sequentially. Repeat that identical input on the candidate and check the whole recorded path, the passenger and the ledger.

## Repeating the ledge with a fixed spring dose

[Ten readings](driver-clock.json) · [Guest view](driver-clock.png) · [Stopped save](clock-footprint.json) · [Test code](https://github.com/TheApple05/Flow/blob/8660c65745d42cc5c2ff92369cda835e78ae7b4c/tools/flow_boats.py#L249-L357)

**The dry boat lost the player again.** Both clients and the dedicated server used the same alpha.52 installation as above. The operator froze the loaded world before the guest joined. On a fresh copy of the public Cove, the operator stopped waves at step 215, tide at 220 and the spring at 225. The spring had delivered 199,125 units. At step 372 the operator resumed normal time and launched the boat at the original coordinates. The driver was mounted by command and gave no steering input. Only the setup runs on a fixed clock.

| Reading | Boat Y | Water reported to the driver |
| --- | ---: | --- |
| Before the wave | 62.525 | Six to eight eighths at Y 62 |
| First after | 62.512 | Six eighths in all six columns |
| Second after | 62.270 | Four to eight eighths, with the highest contact 0.057 blocks above the rail |
| Third after | 61.501 | The highest contact was 0.825 blocks above the rail |
| Last | 60.000 | The boat rested on the ledge |

The 49-column wave raised storage from 13,158,031 to 13,220,751 units. The operator counted zero riders, 50% cargo, no water aboard and an upright hull. The independent decoder found the same water total, one boat and an empty bilge in the stopped save at step 652. The driver and guest are sampled in sequence, so these measurements locate the loss of support without resolving the exact frame of the first contact.

To compare builds, run the same `--boats --driver-crest` test and compare all five setup readings. Do not compare absolute water totals from the earlier unsynchronized run. The shoreline had exchanged a different volume with the sea.
