# Cascade Cove · alpha.60

[Source `82ff694fb99452ed997e6f42abaecc70d7eef2d6`](https://github.com/TheApple05/Flow/commit/82ff694fb99452ed997e6f42abaecc70d7eef2d6) · [Previous playtest](../alpha59/README.md) · [Roadmap](../../../FLOW-ROADMAP.md#next-playable-goal) · [Horizon revisions](../upstream.md)

## Light on moving water

The [alpha.59 foreground](../alpha59/plane-lip-smooth.png) had broad glossy folds. At the same wave step, all five foreground samples lost fine detail relative to [alpha.58](../alpha58/plane-lip-smooth.png). The [view below](../alpha59/plane-under-smooth.png) looked like a smooth blue ceiling. A [recovered chest boat](../alpha59/capsize-seated.png) had a pale triangular patch below its bow.

The reference is [Symplect3D’s mix of swell and small ripples](https://github.com/tuzuminami/symplect3d#readme). Its [shoreline](https://github.com/tuzuminami/symplect3d/blob/main/docs/images/gallery/01-shoreline.jpg) preserves fine openings where light reaches the bed. Its [underwater example](https://github.com/tuzuminami/symplect3d/blob/main/docs/images/examples/clear-water-below.jpg) shows a separate layer of moving light on solid surfaces. These are visual references. The captures here come from Horizon.

- **Large waves and small ripples.** [Bruneton, Neyret and Holzschuch](https://doi.org/10.1111/j.1467-8659.2009.01618.x) treat the visible size of a wavelength as a lighting problem. [GPU Gems](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-1-effective-water-simulation-physical-models) separates the large surface from shorter waves in the normal. Flow keeps the simulated face responsible for most of the transmitted light. The [lagoon shader](../../../flow/assets/flow/shaders/pipeline/lagoon.wgsl) gives each local group three crossing waves. Projecting each direction onto the pixel footprint lets narrow ripples fade independently as the camera turns. It is a filter on the visible slopes. It does not include a full reflection model for unresolved waves.
- **Underwater.** [Ocean lighting through water](https://www.microsoft.com/en-us/research/wp-content/uploads/2016/12/rtwave.pdf) depends on distance. A reflection off the bottom goes further than light scattered at a moving fold or foam just overhead. The latter now attenuates along the path to the swimmer. The existing fog still covers the distance to the floor. No extra mass, foam particles or server messages are added.
- **Boat.** The [mesh](../../../flow/src/shore/keel.rs) still meets the hull on a one-sixth block grid. Lighting now follows the continuous slope of the rim near the timber. From air, adjoining faces along that curve share the same side of the water. The [previous drifting start](../alpha59/README.md#missed-capsize-during-drift) remains a separate gameplay case.

## Revisions

Flow tree `3d32062384ecd6f4c003efe15941b82338fb5926` · SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186` · Stock Windows 26.4.1 nightly `0632bb989214233e82dcd837950a521c15d97d02`

The [upstream main revision checked at the source change](https://github.com/horizon-rust/horizon/commit/0002909688f70863bb8e4c397f78a834b4793f75) does not supply the mod’s short-wave shader. The [development change](https://github.com/TheApple05/Flow/compare/0657c6d8c3b3213d7aa6c0f66b7800326125ad17...82ff694fb99452ed997e6f42abaecc70d7eef2d6) changes the lagoon shader and version metadata. The water solver, hull dynamics, world, finite spill path and network protocol are unchanged.

## Package checks

The [optimized SDK suite](tests.txt) passed 326 tests with zero failures and the separate profile ignored. The composed shader passed Naga validation and emitted 94,268 bytes of SPIR-V. Both native projects built. The archives were checked member by member against the pinned revision. All six public API layouts match [alpha.59](../alpha59/packages.json).

| [Archive verification](packages.json) | Bytes | Source members checked | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 479,928 | 84 | `2138732cf4f47c4ef4ef7747981db3960c276680aa1310d4034112d0bd23e3bc` |
| [Flow Visuals](visuals.json) | 151,472 | 23 | `f83f9a4aa0f91845006a60d9f018c6906ffb10efa80ca04e2a3f23a281ce0d23` |

The [unmodified Horizon launcher 0.2.178](install.json) built the Windows x64 client in 71 seconds and the dedicated server in 78 seconds on the prepared stock toolchain. Each has only Flow. Both [native library hashes](libraries.json) match the files on disk. The common installed source is `202d3c77c6f2a1031a55f1516a80233127c185c9a19f85ac945c0e47dd809997`. These are unsigned native mods. Install on a disposable copy and use matching clients and server.

## One wave from four heights

| View | Alpha.59 | Alpha.60 |
| --- | --- | --- |
| From the surface | ![Broad glossy creases](../alpha59/plane-lip-smooth.png) | ![Crossing ripples and the turquoise crest](plane-lip-smooth.png) |
| From above | ![Raised view before](../alpha59/plane-high-smooth.png) | ![Raised view after](plane-high-smooth.png) |
| From below | ![Uniform underside](../alpha59/plane-under-smooth.png) | ![Ridges overhead](plane-under-smooth.png) |

[Level with the surface](plane-level-smooth.png) · [Realistic above](plane-high-realistic.png) · [Realistic below](plane-under-realistic.png) · [Measurements](crossing.json)

The first three columns of numbers below measure fine detail in **Smooth** at 1,024 × 576. The three versions held the same numbered water packet, 478, at step 480 with the same viewpoint, sun, settings and world. The last two held 13,949,564 and 13,947,192 units respectively. Small wave and entity differences remain. The two squid in the new underwater frame are outside both sampled squares.

| 128 × 128 square, top left (x,y) | [Alpha.58](../alpha58/crossing.json) | [Alpha.59](../alpha59/crossing.json) | Alpha.60 |
| --- | ---: | ---: | ---: |
| Waterline (240,408) | 4.71 | 2.06 | 5.25 |
| Waterline (480,395) | 7.63 | 5.64 | 7.84 |
| Waterline (630,420) | 6.87 | 4.68 | 7.40 |
| Raised (423,360) | 1.79 | 0.98 | 1.85 |
| Raised (563,420) | 2.92 | 2.05 | 3.42 |
| Submerged (330,14) | 0.26 | 0.25 | 0.99 |
| Submerged (540,54) | 0.21 | 0.22 | 1.31 |

For each square, take the mean of the three RGB channels on a 0–255 scale. Subtract the square’s mean. Multiply by a separable Hann window. From the unnormalised 2D Fourier transform, sum squared magnitudes between 24 inclusive and 52 exclusive cycles per square. Divide by the pixel count and by the sum of squared window weights, then take the square root. This measures RMS contrast at wavelengths of about 2.5 to 5.3 pixels. It cannot distinguish fine detail from noise on its own.

The close view has more fine ripples and fewer broad dark outlines. Strong parallel silver streaks remain at lower right. A small violet dot is still visible in the lip shot. The underwater view shows moving folds above an indistinct distant bed. Across the same camera line, neither style flagged any of the 316 underwater columns or 88 inlet rows. The geometry control flagged 316 and 67. The largest four-pixel change in the raised view reached 30.67 in Smooth and 31.33 in Realistic. The three live underwater particle samples had zero violet pixels and 3, 0 and 1 grains.

All twelve poses submitted the same packet. Closing the inlet, reopening and closing it again changed the outer quad count from 336 to zero, 336 and zero. The simulation resumed for 21 steps. The final save held 13,560,044 units at step 846, with no unexplained water.

## Back to the original cameras

| Scene | Alpha.54 | Alpha.60 |
| --- | --- | --- |
| Incoming waves | ![Before, from the shelter](../alpha54/crest-smooth.png) | ![Short ripples over the darker troughs](crest-smooth.png) |
| Guest on shore | ![The old turquoise band under the hull](../alpha54/crest.png) | ![Timber meets a curved trough in the water](driver-crest.png) |

In the first pair, compare the foreground, especially the light on the bed and the broken reflection to the right of the rock. The second pair uses the same shore viewpoint. The boat drifts, so its position, the size of the rider in frame and the water phase differ. The bright slab under the bow has gone in this view. The [Realistic view](crest-realistic.png) still has conspicuous parallel lines near the edge.

### Returning to Smooth

At 1,024 × 576 on High with seven chunks and a 24 FPS cap, [all 26 submissions](study.json) drew geometry. Each position held the same water packet across its style changes. Compare the first and last Smooth frames at each position. The [return image](crest-smooth-return.png) for each has `-return` after the style name. The last two columns show the mean absolute difference over all RGB samples on a 0–255 scale and the largest absolute change in any channel.

| Camera | Packet | First and last draw count | Mean | Maximum |
| --- | ---: | ---: | ---: | ---: |
| [Curtain](curtain-smooth.png) | 184 | 2,306 | 0.8316 | 7 |
| [Channel](channel-smooth.png) | 316 | 2,369 | 0.0698 | 2 |
| [Breaking wave](crest-smooth.png) | 451 | 2,475 | 0.0004 | 1 |
| [Estuary](estuary-smooth.png) | 583 | 2,171 | 0.0041 | 2 |
| [Swimmer](window-smooth.png) | 712 | 2,269 | 1.7821 | 12 |

The largest difference was under the surface, where 3,346 of 589,824 pixels changed by more than eight in any channel. The [channel without wet banks](channel-wetness-off.png) submitted 296 fewer quads. Each time the simulation resumed it advanced 28 steps. The final save held 13,944,170 units at step 743. Every recorded water balance closed.

[Realistic waterfall](channel-realistic.png) · [Smooth estuary](estuary-smooth.png) · [Realistic estuary](estuary-realistic.png)

### A guest watches the rower

The [two-player test](driver.json) used the same [Cove](../world.json) on a dedicated server. [Before input](driver-before-stroke.png), a passing wave left the paddle at rest. The guest saw 12 hull cells and no blade entries. The [first stroke](driver-stroke.png) made one dip and the [second](driver-wake.png) made two in total. After release the angle held at 232 milliradians and the two dips faded. The [occupied boat](driver-rowing.png) travelled 6.533 blocks and turned 79.999 degrees with a half load. The [seat](driver-seat-above.png) remained dry.

The starting 13,158,031 units plus the 62,720-unit wave give 13,220,751 units. That agrees with the server and the [stopped save](clock-footprint.json) at step 914. The save retained one rider and a paddle angle of 0.23184 radians.

## Flood, restart and recover

| After reboarding in alpha.59 | After reboarding in alpha.60 |
| --- | --- |
| ![Pale triangle under the left side of the bow](../alpha59/capsize-seated.png) | ![Small broken reflections below the bow](capsize-seated.png) |

The isolated [two-client run](capsize.json) started with 13,157,944 units. The independent paddle test above had 87 more. Compare conservation within each run. The boats rise and drift between shots.

1. A slow 212,992-unit wave left 3,072 units in the [hold](capsize-flooded.png). All 3,072 survived the dedicated server restart. Bailing returned the water. The [empty hull](capsize-afloat.png) rose from Y 60.030 to 62.672.
2. After two successive moves under one eighth of a block, the fast wave delivered another 212,992 units. The third charge reached 106.2% of the capsize threshold and ejected the rider. Both clients reported [180° of roll](capsize-inverted.png) and blocked boarding.
3. An empty-hand click at 1.463 blocks [righted the boat](capsize-after-attempt.png) without boarding it. At 1.994 blocks the next click seated one rider. The half-loaded boat stayed dry over [4.011 blocks and a 59.377° turn](capsize-rowing.png).
4. The server at step 2,040 and the [save at step 2,055](rescue-footprint.json) both held 13,583,928 units. This accounts for both waves, including water that briefly occupied the boat.

In the new view the pale triangle below the bow is gone. Several small facets still catch the light beneath the rider. This covers a settled start. It leaves the [drifting case](../alpha59/drift.json) open.

[Upstream main at the boat test](https://github.com/horizon-rust/horizon/commit/545ce6e7c176ca549d9383160e2918f0310c685f) changed a mob benchmark. The [tested runtime](install.json) stayed fixed. These local functional checks establish neither a frame rate comparison nor a result on separate computers.

## Village dam and laboratory

![The first opening from the gravel road](gates-sluice-1-near.png)

The [dedicated replay](gates.json) installed the same package on a server and two clients. Both players saw 165, 314, 783 and 879 eighths downstream over two open and close cycles. The server kept 4,488 eighths throughout. The chest boat travelled 7.8125 blocks downstream and changed heading by 1.906°.

- At the [closed gate](gates-sluice-0-near.png) neither player saw an active spill. At the first opening the near client drew two falling faces from 14 candidates and the [far client](gates-sluice-1-far.png) drew one from 23. After the second closure both were at zero ([near](gates-sluice-4-near.png), [far](gates-sluice-4-far.png)).
- The separate lab kept 800 eighths. One moving reading differed by one eighth, 164 versus 165. Both players saw 165 after dividing the tanks. Each saw 110,610 fresh units across 63 tray cells after restoration.
- The guest rejoined and the dedicated server restarted. Both checks found the dam active with zero shore error. Remote shore steps advanced from 74 to 153. A denied panel change left the setting at 100. The permitted edit changed it to 110 and restored 100.

**Still too flat.** The spill has a short white edge, but most of the gate still looks like a blue wall. At the [second opening](gates-sluice-3-near.png) the broken sheet hardly shows. Watch the vertical gap from the sill to the gravel in these views when judging the next change.

[Upstream main at the dam test](https://github.com/horizon-rust/horizon/commit/e95d40300ab3521032cbd509967df2d0649c0bbe) includes an extra field in a fluids test fixture. It leaves this spill path unchanged. The runtime and package are the same ones used in the boat test.

## Upgrading from the public alpha.50

![Horizon asks to back up the save](upgrade.png)

The [recovery check](../../../tools/flow_recovery.py) now recognises [alpha.50](../alpha50/README.md) as a starting version for the loaded, single-tank fixture. It verifies FBW1 and FBR2 headers and compares the stopped ledger with the actual blocks in four chunks. This is the same layout as the [older test](../alpha50/README.md#upgrading-a-copy). It rejects frozen, unloaded, multi-region and weather-exchange layouts in this fixture.

The [run](upgrade.json) used the public alpha.50 package to make a fresh world and a separate stopped copy for each destructive operation. Both versions used stock 26.4.1 on Windows.

- The initial tank held 1,080 eighths, split 702 and 378. The spring had supplied 280. Horizon offered a backup. All 27 files in the ZIP matched the originals, excluding the session lock. After opening in alpha.60, the tank held 1,124 eighths and the spring counter read 324. The extra 44 are accounted for.
- The survey found a waterfall with 247 eighths, 38 moving cells, 11 falling cells and one possible supply. The test adopted the flow on the copy, restarted and released the supply. A protected fountain stayed intact. After re-enabling, 42 more eighths from the spring raised the active region from 413 to 455.
- **Stock Horizon gave no warning and made no new backup when it opened the disabled copy without the mod.** The gate remained intact. The ordinary stream occupied 50 cells again. Equal cell counts alone do not establish an identical flow pattern.
- A separate restore used the original game and mod. The old tank then held 1,132 eighths with 332 supplied. The fountain and 50-cell stream returned. The original stopped save and disabled copy both retained their hashes.

Keep the whole stopped world and its original versions. These checks do not establish safe in-place conversion of an arbitrary existing stream.

## Visuals on a host without Flow

A [separate native client](standalone-visuals.json) joined an unmodified Horizon LAN host. The [guest](client-only.json) cycled through [Smooth](visuals-guest-1-smooth.png), [Realistic](visuals-guest-2-realistic.png), [Voxel](visuals-guest-3-voxel.png), [off](visuals-guest-4-off.png) and [Smooth again](visuals-guest-5-smooth.png). Both players kept exactly the same water blocks through all five settings. The tank started with 800 eighths. The host then opened the gate. The guest and host agreed on the same [128 occupied water cells](visuals-open.png), 25 downstream. Stock rules govern the open tank. Cell count here is a check on client agreement.

| Off | Smooth |
| --- | --- |
| ![The stock tank](visuals-guest-4-off.png) | ![Tinted water above the bedrock](visuals-guest-1-smooth.png) |

**Visual gap.** Smooth and Realistic are hard to tell apart in this calm elevated tank. The side looks like tinted glass. The guest package changes local rendering and carries none of the server’s shore physics. Judge ordinary streams and lakes separately from the detailed simulation at the Cove.

## Installing the public download

Downloaded [all nine prerelease files](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.60) without signing in to GitHub. [The checks](public.json) matched all eight entries in `SHA256SUMS.txt`, 926 files in the source snapshot and 84 gameplay files. The tag points to [`a085c3f`](https://github.com/TheApple05/Flow/commit/a085c3f2ae15c86c335a9d68432fbf14b2aeabfd). The gameplay tree is the same as [`82ff694`](https://github.com/TheApple05/Flow/commit/82ff694fb99452ed997e6f42abaecc70d7eef2d6).

With an empty launcher folder and native build cache, the official 0.2.178 launcher listed and downloaded `nightly-2027-01-01-0632bb9`. Minecraft preparation stopped at a version manifest with no local game jar. This run reused previously prepared Minecraft 26.4.1 resources from stock Horizon. The game manifest, asset index and resource manifest matched. A fresh sign-in and purchase check remain untested.

The launcher compiled the downloaded `Flow.hmod` for the new **PublicFlow** instance and exported a dedicated server. Both [fresh manifests](cold-install.json) selected only Flow 0.2.0-alpha.60 and matched the [earlier install](install.json). [The earlier DLLs](libraries.json) have different hashes. Verify the public package and installed source digest. These native builds have no byte-for-byte reproducibility claim.

### Playing the downloaded world

The [newly compiled client](cold-install.json) loaded the downloaded `CascadeCove.zip`. [The Travel menu](public-map.png) took the player to all nine destinations in Spectator, at the exact nine expected block positions. [Explore](public-explore.png) returned the player to the deck in Creative. Simulation advanced from step 1,232 to 1,271 after the return. The [saved water reading](public-play.json) balanced at step 1,272 with 14,199,885 units stored.

The Hold setting stayed on across six graphs while the world advanced from step 426 to 527. A draft left gravity at 100% until Apply changed it to 110%. A [conflicting change to 102%](public-conflict.png) superseded a stale draft. The final edit restored 100%, including on disk.

Three views show where the water still falls short. [Mirror Lake](public-lake.png) reads as a series of flat blue steps, [Whispering Creek](public-creek.png) is hard to see between leaves and [Tropical Lagoon](public-lagoon.png) has bright repeating streaks. These are the first views after travel with the HUD visible. Loading, viewpoints and reflections can each affect the result. Revisit the same positions after the surfaces have settled.

## Thirteen seconds at Cascade Cove

[Download the silent 720p clip](https://github.com/TheApple05/Flow/raw/refs/heads/develop/river-life/flow-proof/cove/alpha60/Flow-Cascade-Cove.mp4) · [Cameras and water readings](takes.json) · [Video verification and SHA-256](clip.json) · [Background transfer readings](film-background.json)

| Playback | What to watch | Setting | Simulation steps around export |
| --- | --- | --- | --- |
| 0–5 s | The front of a wave changes from sky blue to green as it crosses the rocks. | Smooth, noon | 146–253 |
| 5–9 s | Look through the gaps between falling strands and down at the broken current beside the post. | Realistic, noon | 381–473 |
| 9–13 s | A copper reflection crosses the inlet below the lanterns. | Realistic, sunset | 603–696 |

The [capture tool](https://github.com/TheApple05/Flow/blob/82ff694fb99452ed997e6f42abaecc70d7eef2d6/tools/flow_take.py) exported consecutive frames in the original alpha.60 client, using the same world bytes as the public download. High quality, clear weather, caustics on, seven chunks. The cuts omit setup between views. All six before and after water readings balanced. At shutdown the save contained 13,644,257 units at step 701, exactly the starting amount plus the feed and net exchange.

Horizon exported at 24 fps. All 312 H.264 frames decoded at 1280 × 720. Within each shot the brightness changed between every pair of consecutive frames. The export cadence cannot tell us the frame rate in ordinary play.

## CPU time at the waterfall

**The falling water took the most CPU time in all five conditions.** In clear weather the median for the [fall phase](https://github.com/TheApple05/Flow/blob/82ff694fb99452ed997e6f42abaecc70d7eef2d6/flow/src/shore/view.rs#L1949) was 108.60 µs per frame. That includes the moving curtain, detached droplets, side streams and mist. The median sum of all eleven measured phases was 288.46 µs. There is no measurement of the cost of a single effect inside the fall phase.

[All 25 windows](cpu.json) · [Backup activity during the run](background.json) · [Phase definitions](../timings/mesh.md) · [Test procedure](https://github.com/TheApple05/Flow/blob/82ff694fb99452ed997e6f42abaecc70d7eef2d6/tools/flow_perf.py#L208)

Used the [original client DLL](libraries.json) built from the same package as the release, stock nightly `0632bb9`, the public world, Auto quality, default textures, 960 × 540 offscreen, render distance 4, Vulkan on an RTX 3090. The test harness used a two-logical-CPU affinity mask. We looked from (8.5, 65, 18.5) towards (0.5, 67.5, −9.5). Each row has five consecutive 240-frame windows in one running game. Values are medians of mean CPU µs per frame. The last column sums all phases within each window first, then gives the median and observed range.

| Setting | Water steps | Fully interpolated frames / 1,200 | Fall | Sea | Grid | Submit | All phases |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Smooth, clear | 170 → 254 | 4 | 108.60 | 45.63 | 37.67 | 32.20 | 288.46 (259.68–305.66) |
| Smooth, frozen | 276 → 276 | 1200 | 105.55 | 84.94 | 32.75 | 67.60 | 352.94 (350.66–371.87) |
| Smooth, rain | 420 → 507 | 5 | 111.29 | 43.94 | 40.45 | 35.16 | 303.39 (287.02–307.44) |
| Optics off, rain | 529 → 614 | 8 | 115.21 | 42.56 | 42.38 | 27.12 | 258.25 (255.11–294.22) |
| Realistic, rain | 636 → 723 | 6 | 119.39 | 39.55 | 44.18 | 38.05 | 316.18 (310.74–339.16) |

All ten before and after balances closed. Freezing the server held the entire shore reading at step 276 while the renderer kept drawing. Rain continued for the final two rows, and the water continued evolving between conditions. The optics-off row is diagnostic. These numbers include instrumentation, exclude GPU work and omit engine work outside the measured sections. They do not rank the styles or establish a frame-rate improvement over stock.

The next optimization must preserve every visible sheet and drop. Compare the emitted geometry and its ordered digest on the [shelf fixture](../timings/mesh.md) before comparing timings.

## Limits of this checkpoint

These are in-game checks on one Windows x64 PC. The dedicated clients, server and separate LAN test all ran locally. This build has no matched uncapped timing result, external multiplayer proof or claim of parity with stock. The [earlier measured losses](../timings/river/README.md) are a reason to expect a cost. Use a disposable world. Changes to an existing stream can outlast the mod. [Installation and recovery](../../../FLOW-GUIDE.md) · [Remaining work](../../../FLOW-ROADMAP.md#delivery-plan).
