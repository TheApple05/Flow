# Cascade Cove · alpha.55

[Source 1d53fa6](https://github.com/TheApple05/Flow/tree/1d53fa63a092aa47e44bcb72966a1b3dc39b6777/flow) · [Alpha.54 comparison](../alpha54/README.md) · [Roadmap](../../../FLOW-ROADMAP.md#next-playable-goal) · [Horizon versions](../upstream.md)

The old [guest view](../alpha54/crest.png) shows a bright hull over a flat sheet. In the [open inlet](../alpha54/crest-smooth.png) a broad reflection hides the slope. Look for three things in the same views. Can you see the bow pressing into the water? Can you trace the dark face of a wave to a thin, lit crest? Is the bed still visible in the shallows?

## Reproducible build

Flow tree `251dd97a8aefe168b98a12a6b3b9c1073c9ec8db` · Horizon SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186` · 26.4.1 · Windows x64

The [optimized tests](tests.txt) passed 311 checks. Four new regressions cover the wet section of the hull, the camera crossing a leaning wave, weak signed currents, and a thin spill crossing dry gravel or falling over a drop. The isolated mesh profile was skipped. These checks give no FPS estimate.

| Archive | Size in bytes | Source files checked | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 465,033 | 83 | `171f02822e6ca0d9cca14986f3e756a7d205251e16e4a10d9c7b8db429692cd3` |
| [Flow Visuals](visuals.json) | 145,569 | 23 | `3d181c91f5b056033eff8f9cc4c2095f8338845c48c0df62d0df1e0dd53f696b` |

[Both archives](packages.json) passed the Horizon CLI checks and a file comparison against the source at the revision above. Flow exposes the same six API layouts as [alpha.54](../alpha54/packages.json). Both archives contain unsigned native mods. Gameplay checks use Flow alone.

## Standalone installation

[Horizon Launcher 0.2.178](install.json) built the client and dedicated server separately from the checked Flow archive. The stock Windows nightly was `0632bb989214233e82dcd837950a521c15d97d02`, the same as [alpha.54](../alpha54/install.json). The launcher reused its stock toolchain and API cache. It reported 71 seconds for the client and 87 seconds for the server. A cold cache can take longer.

Each [installed library](libraries.json) matched its own native manifest. Both listed only Flow 0.2.0-alpha.55, with no trial flag and no omitted mod. The installed source SHA-256 is `ff837275bdb84ef05d54b07e0854ed33ac4d1aebc487a83dec8fb54966ccd8aa`. It identifies extracted files. Use the archive checksum above to verify a download.

## Five camera positions

[Capture log](study.json) · [Smooth inlet](crest-smooth.png) · [Realistic inlet](crest-realistic.png) · [Geometry only](crest-geometry.png) · [Waterfall](curtain-smooth.png) · [Channel](channel-realistic.png) · [Estuary](estuary-realistic.png) · [From below](window-realistic.png)

At 1024 × 576, seven chunks, clear noon and High detail, each of five positions held the same server state and received packet while switching between Smooth, Realistic, Voxel, geometry only and Smooth again. The channel also turned wetness off and back on. The render count fell by 289 quads without wetness. Server balance error was zero at every hold and after every resume. The clock advanced another 28 supply steps each time.

| Camera | Server step | Received step | Smooth quads before and after |
| --- | ---: | ---: | ---: |
| Falls | 195 | 193 | 2,253 |
| Channel | 326 | 325 | 2,427 |
| Inlet | 456 | 454 | 2,474 |
| Estuary | 587 | 586 | 2,182 |
| Below the surface | 717 | 715 | 2,259 |

All five original [alpha.54](../alpha54/README.md#five-views-of-the-cove) camera positions and targets match. The clocks differ between runs. For example, alpha.54 held the inlet at step 461, five steps later. The return check compares geometry counts within a run. It cannot guarantee identical pixels or identical waves across builds.

| [Alpha.54](../alpha54/crest-smooth.png) | [Alpha.55](crest-smooth.png) |
| --- | --- |
| ![Earlier inlet in Smooth](../alpha54/crest-smooth.png) | ![New inlet with more visible ripples](crest-smooth.png) |

More of the bottom shows through near the stone steps. The passing wave has a turquoise lip, but the middle of the water still reads as a broad gray patch. The short ripples repeat in diagonal bands. The two continuous styles are hard to distinguish. The waterfall needs more small holes in the foam at the foot of the cliff.

## Inlet and waterline

[Transect log](inlet.json) · [Open sea](offshore-swell.png) · [Above](plane-high-realistic.png) · [Submerged](plane-under-smooth.png)

Opening, blocking, reopening and closing the inlet drew 336, 0, 336 and 0 offshore quads. The final waterline view drew 217. All 12 held transect frames used packet 478 at step 480. No column out of 316 exceeded the underwater brightness step threshold of 31 in either lit style. The median changes were 2.33 in Smooth and 2.00 in Realistic. Above water, neither lit view had a row above 31 in the 88-row inlet strip. The geometry control had 67. The original left-hand wedge is outside the underwater strip and still visible. The overhead view also exposes the straight sides of the active water area. The particle check found five grains, then zero at minimum detail, then one after restoring detail. The final save held 13,560,457 water units at step 846.

## Steering over the ledge

[Two clients](driver.json) · [Fixed camera](driver-crest.png) · [Seat](driver-seat-above.png) · [After rowing](driver-rowing.png) · [Stopped save](clock-footprint.json)

The spring ran for 225 steps. With swell, spring and inlet switched off, adding 1,280 units to each of 49 columns raised the total from 13,158,031 to 13,220,751 units. The lowest of the ten Y readings was 62.464. After the pulse the 50% loaded chest boat still had its driver, no bilge water and no inversion. Steering moved it 4.095 blocks and turned it 59.495 degrees. The independent save reader found one boat, zero water aboard, no dirty cells and the same balanced total at step 831.

The spectator used the [old berth](../alpha54/crest.png). The drifting boat ended up 3.44 blocks away horizontally, toward the left of that frame. The [second view](driver-rowing.png) follows the boat. The surrounding stone and trees have more visible reflections, but the blue-green wedge beneath the hull still stands out. This is a settling pool. The later image shows the result of steering and cannot establish the shape of the wake during the stroke.

![Guest view after steering](driver-rowing.png)

## Village sluice

[Dedicated run](gates.json) · [First opening](gates-sluice-1-near.png) · [Closed near view](gates-sluice-4-near.png) · [Closed far view](gates-sluice-4-far.png)

The server held 4,488 eighths through both open and close cycles. The two downstream samples differed during the first opening (147 and 165), then matched at 281, 752 and 847. The separate divider held 800 eighths. The chest boat travelled 5.195 blocks downstream and turned 3.678 degrees during the gate sequence. The dam stayed active through reconnect and restart. The boat returned at the same horizontal position and heading. Distant steps advanced and the shore still balanced.

The light on grass breaks into smaller patches than in [alpha.54](../alpha54/dam-sluice-1-near.png). A hard cyan edge persists on the gravel, and the spill under the raised gate still looks like a sheet of glass. The boat position varies with the flow.

## Repeat the checks

Use a fresh copy of [Cascade Cove](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/CascadeCove.zip) for each run. The [standalone guide](../../../FLOW-GUIDE.md) explains the installation and native trust decision. The capture tools take the executable, control client, resources, world and output paths. Use the copies at [1d53fa6](https://github.com/TheApple05/Flow/tree/1d53fa63a092aa47e44bcb72966a1b3dc39b6777/tools).

- Run `flow_coast_views.py --study` for the five cameras and `--offshore --transect --window-particles` for the inlet.
- Run `flow_loopback.py --boats --driver-crest` with the dedicated server and two clients. Read the stopped server's `shore.bin` with `flow_water_check.py --footprint -4 14 -2 16`.
- Use `flow_loopback.py --permissions --graphs --panel --dam-boat` for the two gate sites and restart.

Alpha.55 is a development build. These runs cover one Windows host. They leave frame cost against stock Horizon, lower-end hardware, cold-cache installation, other operating systems, removal, save migration and final visual acceptance open. The [alpha.54 recovery run](../alpha54/README.md#flooding-righting-and-steering) remains the latest full capsize and recovery test.
