# Cascade Cove · alpha.56

[Source 537be16](https://github.com/TheApple05/Flow/tree/537be166c2aeba3b631e36dd4e9fd040d0b78a3c/flow) · [Previous views](../alpha55/README.md) · [Roadmap](../../../FLOW-ROADMAP.md#next-playable-goal) · [Horizon versions](../upstream.md)

At the [old berth](../alpha55/driver-rowing.png), a cyan polygon sits below the chest and oar. The bright reflection at the [mouth of the inlet](../alpha55/crest-smooth.png) hides which side of the wave is coming toward the player.

## What changed

A facet looking into the next wave reflects dark water. Light from the sky catches a smaller part of the ridge. Local strain and current break the surface into short, irregular folds. The [shader](../../../flow/assets/flow/shaders/pipeline/lagoon.wgsl) keeps the quiet pool smooth when that forcing disappears.

The [boat mesh](../../../flow/src/shore/keel.rs) divides each affected cell into sixths. The rim darkens under the rail. The [client](../../../flow/src/shore/hulls.rs) checks each paddle separately as it enters the water. A wet entry records where the blade hit. Up to four recent contacts can bend the reflections and leave a little froth for up to 2.6 seconds. The [server](../../../flow/src/vessel.rs) still owns displacement, paddle impulses and the water budget. The ripples add no water.

## Build

Flow tree `1d15842e12c8f2337acad3fc90c4a4fc89b50efe` · SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186` · Windows x64

The [optimized SDK suite](tests.txt) passed 314 tests. New cases cover a paddle turning through the end of a rotation, a wet entry staying behind as the boat moves and a full source at the edge of a gravel shelf. The separate mesh profile was skipped. Frame cost is unknown.

| Archive | Bytes | Members compared to source | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 468,319 | 83 | `66d674841376ab2b5ac3997635cf21f840bc9f758adf2f7931d748d1a7aa18c9` |
| [Flow Visuals](visuals.json) | 147,460 | 23 | `ecec47c65dad976e50bca24b0e76ace0d006df6119c8da66b0b1803ebfab10e1` |

The [archive checks](packages.json) cover the pinned source and the Horizon CLI checks. All six exported API layouts match [alpha.55](../alpha55/packages.json). Both packages contain unsigned native code. The isolated installation uses the full Flow mod alone.

## Stock installation

[Horizon Launcher 0.2.178](install.json) built a new client instance and a separate dedicated server from the unpacked Flow.hmod on 26.4.1 nightly `0632bb989214233e82dcd837950a521c15d97d02`. Its existing toolchain and stock API cache were warm. The launcher reported 68 seconds for the client and 76 for the server.

The [two library hashes](libraries.json) matched the files on disk. Both manifests name the same installed source `0c7967f2a16f165405ae50b8360e0835427c8518c6c676ea93b9c564f6cb2ee2`. Neither omitted a mod or used a trial build. The SDK check and launcher installation establish what is available to run. The visual test is whether a guest can read the hull, distinguish the blade entry from its wake, and see the wave face from the low inlet camera.

[Upstream main](https://github.com/horizon-rust/horizon/commit/0f2b8ef38ea4c5fe50c5480be624a980ca485dd6) was checked separately. The in-game comparison uses the same installed Horizon version as alpha.55.

## Five cameras and the waterline

The [view sequence](study.json) used the [published Cove](../world.json), clear noon, 1024 × 576, seven chunks and a 24 FPS cap. Each of the 26 frames used the stock client's offscreen renderer. The server held its state during the style changes and ran 28 more supply steps at each stop. Water error was zero before and after each hold.

| View | Server step | Displayed packet | Smooth quads at entry and return |
| --- | ---: | ---: | ---: |
| [Curtain](curtain-realistic.png) | 196 | 196 | 2,230 |
| [Channel](channel-smooth.png) | 327 | 325 | 2,396 |
| [Mouth of the inlet](crest-smooth.png) | 457 | 457 | 2,445 |
| [Estuary](estuary-smooth.png) | 589 | 589 | 2,171 |
| [From below](window-realistic.png) | 720 | 718 | 2,263 |

Each camera returned to the initial Smooth submission count after Realistic, Voxel and geometry alone. Disabling wet banks removed 286 quads in the channel. This checks draw counts and continuity of the displayed packet. Ripples and particles can move between screenshots.

| [Alpha.55 Smooth](../alpha55/crest-smooth.png) | [Alpha.56 Smooth](crest-smooth.png) |
| --- | --- |
| ![Earlier sky reflection](../alpha55/crest-smooth.png) | ![Narrower highlights across darker water](crest-smooth.png) |

The positions and targets match. The inlet was held at step 456 in alpha.55 and 457 in alpha.56. The shape is easiest to see with [optics off](crest-geometry.png). In Smooth the bright sky covers less of the pool. The center reads darker and more of the green shallows show through. [Realistic](crest-realistic.png) still repeats small parallel ripples in the foreground. There are straight breaks at the edges of the [estuary](estuary-smooth.png).

[Crossing the waterline](crossing.json) held step 480 and packet 478. The open inlet had 336 outer quads. Blocking it removed all 336 and reopening restored them. Neither Smooth nor Realistic crossed the horizontal contrast threshold in 88 rows [above water](plane-high-smooth.png) or 316 columns [underwater](plane-under-smooth.png). The geometry control tripped 67 rows and all 316 columns. The scan misses the pale wedges at the sides. At [eye level](plane-lip-smooth.png) the silhouette is still too round. The solver advanced 21 more steps after the hold.

## The paddle test failed visually

The [two-player run](driver.json) used a half-loaded chest boat, an occupied dry seat and the same 62,720-unit broadside pulse as [alpha.55](../alpha55/driver.json). In the [original fixed view](driver-crest.png) the boat moved off to the right. The guest then stayed at one point through the stroke.

| [Before](driver-before-stroke.png) | [During steering](driver-stroke.png) | [After release](driver-wake.png) |
| --- | --- | --- |
| ![Before steering](driver-before-stroke.png) | ![Steering toward the inlet](driver-stroke.png) | ![Looking back at the wake](driver-wake.png) |

The boat moved 3.079 blocks and turned 79.736 degrees. The rider stayed aboard, upright and dry. The [independent save read](clock-footprint.json) found one vessel and 13,220,751 units at step 892, matching the live total at step 870. The reader found no missing water.

![Cyan patch below the rail](driver-rowing.png)

The guest used the full shader at all three probes. The patch around the boat covered 9, 11 and 10 cells. The `dips` counter stayed at zero even while steering. The stopped save's `rowing` angle was 0 radians. The surrounding water never got a clear paddle mark. The [closer camera](driver-rowing.png) shows a cyan patch under the rail. Steering, volume and visual contact are separate checks.

Horizon deliberately [sets a network driver's boat velocity to zero](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/network/lan_vehicles.rs#L927-L940) after accepting the change in position. [Flow](https://github.com/TheApple05/Flow/blob/537be166c2aeba3b631e36dd4e9fd040d0b78a3c/flow/src/vessel.rs#L251-L257) was waiting for speed before it advanced the oars. The same behavior is present in [upstream main](https://github.com/horizon-rust/horizon/blob/0f2b8ef38ea4c5fe50c5480be624a980ca485dd6/crates/horizon-client/src/game/network/lan_vehicles.rs). Use actual travel on consecutive accepted samples for water contact, reject jumps and preserve the engine's controls.

## Water across the village gate

The [dedicated server and two players](gates.json) kept 4,488 eighths through two open/close cycles. Both observers saw 165, 281, 750, 847 eighths downstream in order. The test basin held 800. The boat travelled 6.092 blocks downstream. The guest rejoined, both players returned after restart and the distant simulation advanced with zero balance error.

| [Opening](gates-sluice-1-near.png) | [After closure](gates-sluice-4-near.png) |
| --- | --- |
| ![First spill over gravel](gates-sluice-1-near.png) | ![Water around the closed gate](gates-sluice-4-near.png) |

The near camera reported zero enhanced inland quads before opening and 58 after the second closure. The [far camera](gates-sluice-4-far.png) reported 33 and 56. The fallback counter was zero throughout those four samples. The translucent squares on the gravel are visible even when the enhanced path runs. The first spill itself still needs a draw count.

Use a copy of the save. These checks leave FPS, other hardware, capsize recovery on this exact build and a public release open.
