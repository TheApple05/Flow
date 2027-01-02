# Cascade Cove · alpha.54

[Source 0c102461](https://github.com/TheApple05/Flow/tree/0c102461dbfbaf3c37aabf8a26a51c84e30363a8/flow) · [Roadmap](../../../FLOW-ROADMAP.md#next-playable-goal) · [Playable prerelease](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.50)

Can a player cross a small wave in a loaded boat and still steer? Does the inlet remain continuous as the camera passes below the surface? This development build tests both changes on the same installation. The public prerelease remains alpha.50.

## Build

Flow tree `0aeba79e3b997ec1b464656d3a80e6af0f1d47f7` · Horizon SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186` · Game 26.4.1 · Windows x64

The [optimized SDK suite](tests.txt) passed 307 tests, including the four new checks for boat support, submerged particles, troughs and inlet slopes. The isolated mesh benchmark was skipped. These results give no FPS estimate.

| Package | Bytes | Files compared with source | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 457,113 | 83 | `99669f499cedb0dc40f28333e785ee8f70d65d4ff6a61e06b9e0762898ee8d03` |
| [Flow Visuals](visuals.json) | 140,076 | 23 | `bc842e6e5cf0a87bef91bd4d5d7db27fa8fc54fa6bea90a13144b43315f701e4` |

[Both archives](packages.json) passed the Horizon CLI check and an independent comparison with the pinned sources. The six gameplay API layouts matched [alpha.52](../alpha52/packages.json). The native packages are unsigned. Gameplay tests use Flow alone.

We extracted the checked archive into a fresh project folder. [Horizon Launcher 0.2.178](install.json) used its existing stock toolchain and native runtime. It reported 95 seconds for the client and 104 seconds for the dedicated server on the stock nightly `0632bb989214233e82dcd837950a521c15d97d02`. Both installations listed exactly one native mod, Flow 0.2.0-alpha.54, with installed source SHA-256 `64446cb35d76bb9558bca064ba2869ed1e207f17db308cc23bed2eae3d66ce49`. Neither installation used trial mode or omitted a mod. This hash covers the extracted sources. The checksum in the table covers the `.hmod` archive.

Both [compiled libraries](libraries.json) matched the SHA-256 values in their respective native manifests. The manifests record 92 and 83 seconds before installation completes. The [launcher](https://github.com/horizon-rust/horizon/blob/833aa39ae9668407adead26a92284818d1b135c1/launcher/src/native_mods/pipeline.rs#L661-L875) reports elapsed time again after installation.

## Reproducing the problem

In [alpha.53](../alpha53/README.md#why-six-eighths-could-persist) the driver received six eighths of water across all nine contacts. The [new regression](../../../flow/src/shore/rail.rs) replays the measured hull position and nine saved liquid amounts. It [failed on the previous rule](rail-before.txt) because the first contact remained two eighths below the reference level. The log omits the local path and process ID. On alpha.54, all nine contacts allow a one-eighth rise. At the next estimated resting height, eight rise again. The remaining column has insufficient water.

The [alpha.52 control](../alpha52/README.md#repeating-the-ledge-with-a-fixed-spring-dose) now uses the same [two-client test](https://github.com/TheApple05/Flow/blob/8660c65745d42cc5c2ff92369cda835e78ae7b4c/tools/flow_boats.py#L249-L357) as this candidate. To repeat the comparison, use an isolated dedicated server, two compatible clients and a fresh [Cove](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/CascadeCove.zip) for each package. Run [flow_loopback.py](../../../tools/flow_loopback.py) with `--boats --driver-crest --showcase CascadeCove.zip`. Verify the five setup readings, 50% cargo, dry bilge, rider, movement and zero balance error. Use `--boats` without `--driver-crest` for the separate manual recovery test.

## Crossing the ledge

[Candidate data](driver-clock.json) · [Control data](../alpha52/driver-clock.json) · [Seat from above](seat-above.png) · [After steering](rowing.png) · [Stopped save](clock-footprint.json)

**The alpha.54 boat kept its passenger and steered after the wave.** The alpha.52 boat sank to Y 60 and lost the driver. Each run used two clients on a dedicated server with the same Horizon runtime, public world, launch coordinates, four stacks of iron blocks, setup clock and 62,720-unit pulse.

| Step | Spring input in both runs | Stored on alpha.52 | Stored on alpha.54 | Difference |
| ---: | ---: | ---: | ---: | ---: |
| 200 | 177,000 | 13,408,229 | 13,408,128 | -101 |
| 215 | 190,275 | 13,151,685 | 13,151,588 | -97 |
| 220 | 194,700 | 13,153,606 | 13,153,494 | -112 |
| 225 | 199,125 | 13,158,031 | 13,157,919 | -112 |
| 372 | 199,125 | 13,158,031 | 13,157,919 | -112 |

The final difference came from 85 fewer units entering from the ocean and 27 more leaving it. That amounts to 0.02734 blocks of water across the entire pool. The release point was identical, but before the pulse the two hulls had drifted 1.455 blocks apart horizontally. The clocks match. The exact water surfaces and paths differ. This comparison demonstrates one successful crossing, with no guarantee of success at every berth.

| Measurement | Alpha.52 | Alpha.54 |
| --- | ---: | ---: |
| Y before the wave | 62.525 | 62.456 |
| Lowest Y across ten samples | 60.000 | 62.324 |
| Final Y before steering | 60.000 | 62.523 |
| Riders after the wave | 0 | 1 |
| Water aboard | 0 | 0 |
| Balance error | 0 | 0 |

The driver pressed forward and then added right steering. Without another mount or teleport the boat moved 4.030 blocks and turned 49.455 degrees. It held 50% cargo and one rider. Water rose from 13,157,919 to 13,220,639 units with the pulse, then held through steering at step 794 and an independent read of the stopped save at step 814. The save contained one boat, no water aboard and no pending dirty cells.

![The guest sees the upright chest boat above the ledge](crest.png)

The [earlier guest view](../alpha52/driver-clock.png) showed the boat underwater. Here the seat and floorboards are visible, with a bright cyan area below the hull. The [rowing view](rowing.png) still shows angular patches on the water. Review both during the shoreline lighting work.
