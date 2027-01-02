# Cascade Cove · alpha.59

[Source `be5dd0923fe4e1d71868e98f6d2d598c010c3ca4`](https://github.com/TheApple05/Flow/commit/be5dd0923fe4e1d71868e98f6d2d598c010c3ca4) · [Alpha.58 baseline](../alpha58/README.md) · [Roadmap](../../../FLOW-ROADMAP.md#next-playable-goal) · [Horizon revisions](../upstream.md)

## Following the water through a gate

The [previous spill](../alpha58/gates-sluice-1-near.png) moved a boat 7.8125 blocks but looked like a glass wall. Both observers recorded zero falling faces. The finite solver projects ordinary water levels. Overwriting those levels with full falling blocks would change the amount recovered on reload.

The server now [observes gravity transfers](../../../flow/src/spill.rs) between cells in an enabled finite region. Horizontal equalisation and a long pressure path cannot identify a vertical sheet. After a successful [world commit](../../../flow/src/world.rs), wet endpoints qualify only where a face opens onto air inside the region. At shared endpoints the strongest flux counts once. Rendering cannot add water.

The [client](../../../flow/src/terrain/falls.rs) checks loaded water, open faces, the active shoreline, camera range and elapsed ticks again. Partial cells contribute their local fluid height. The [shader](../../../flow/assets/flow/shaders/pipeline/surface.wgsl) uses the measured eighths to separate a light trickle into strands or fill in a stronger sheet. Darkness, foam settings and the block style apply. The original stock waterfall path remains available.

**Network bounds.** Use matching Flow versions. The message travels from the server to the clients over Flow’s existing channel. There is no client request. A step inspects at most 144 downward transfers and shares at most 48 exposed cells. The server rotates over eight players per region step in the same level and within 24 blocks on each axis. A message is at most 532 bytes before framing. The decoder validates length, coordinates, discharge and face mask before updating anything. The client retains at most 96 hints. Hints expire after six game ticks and the next surface refresh. The separate Visuals distribution does not subscribe to this channel.

## Ripples and the bow

The [previous estuary](../alpha58/estuary-realistic.png) shows short diagonal ridges crossing large areas in parallel. [Water Wave Packets](https://research-explorer.ista.ac.at/record/470) describes waves of limited extent and differing wavelengths. [Guehl et al.](https://pascalguehl.github.io/siggraph2025-wave-noise/) discuss spatial control of wave spectra. Flow uses a small optical approximation for the shortest waves. Three overlapping patches on a triangular lattice give each train a direction, length and phase. The effect fades at distance and follows the existing surface activity and ripple controls. The [larger waves and the boat](../../../flow/assets/flow/shaders/pipeline/lagoon.wgsl) retain their simulated heights. The dry hull now hides the reverse side of the depression when viewed from air.

## Revisions

Flow tree `6b696bdd467aea0ceefc5ce6fdb365f4ec60cb1f` · SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186` · Stock Windows 26.4.1 nightly `0632bb989214233e82dcd837950a521c15d97d02`

On the [upstream main revision checked before the build](https://github.com/horizon-rust/horizon/commit/9bce52257f271ad3c297b1f00485dc645f0a70cc), the [attachment synchronisation change](https://github.com/horizon-rust/horizon/commit/ad8bb7ed1be834d115f4348034eaa2d3a4d6e990) concerns payload clones. The [scaffolding change](https://github.com/horizon-rust/horizon/commit/d6b19c80d7ebc5f36c44dad759491807830e0460) concerns falling blocks. Neither publishes the finite solver’s face transfers. The client input path and public payload interface used here are present in the pinned stock build.

## Package checks

The [optimized suite](tests.txt) passed 326 tests with one isolated profile skipped. It covers closed walls, horizontal and long pressure paths, two face transfers through a single cell, stale hints, fractional heights across a vertical seam and malformed messages. The SDK shader check also compiled both changed shaders. The six public API layouts match [alpha.58](../alpha58/packages.json).

| [Archive verification](packages.json) | Bytes | Source members checked | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 479,233 | 84 | `6a40a9b4f17164cc16e25eed42a792901f872aab53b238ee4728d27c9117dbe7` |
| [Flow Visuals](visuals.json) | 150,776 | 23 | `fea83101d25ee838ea043d4e99526f8039c0b7d2e29a374e997dcadd99905666` |

The [unmodified Horizon launcher 0.2.178](install.json) built the Windows x64 client in 73 seconds and the dedicated server in 83 seconds on the prepared stock toolchain. Each has only Flow. Both [native library hashes](libraries.json) match the files on disk. The common installed source is `943374538810086927510785304a47b73f04cc0e73c745dd66b242bf859285dd`. These are unsigned native mods. Install on a disposable copy and use matching clients and server.

## Opening and closing the village sluice

| Same near camera | First opening |
| --- | --- |
| [Alpha.58 · no falling faces](../alpha58/gates-sluice-1-near.png) | ![Before](../alpha58/gates-sluice-1-near.png) |
| [Alpha.59 · two falling faces](gates-sluice-1-near.png) | ![Discharge on the sill](gates-sluice-1-near.png) |

At the [first opening](gates.json), the near client saw 15 candidate cells and drew two exposed faces. The [far client](gates-sluice-1-far.png) saw 23 and drew one. These are independent views at different instants. The counts include only faces still exposed when that client rebuilt its mesh. Neither camera used a simple fallback. [Before opening](gates-sluice-0-near.png) and after closing a second time ([near](gates-sluice-4-near.png), [far](gates-sluice-4-far.png)) there were zero on both.

**Visual gap.** The near player sees small white streams along the bottom of the sill. From above, most of the gate still looks like a flat wall. [When reopened](gates-sluice-3-near.png) only a small rim shows. This passes the transfer and expiry checks. It leaves the connection from the lip down to the gravel hard to read.

**Gameplay.** Both players reported the same downstream readings of 165, 314, 783 and 879 eighths over two cycles with all 4,488 eighths accounted for. The separate tank retained 800. The boat travelled 7.8125 blocks downstream and turned 1.906°. The guest rejoined. The dedicated server restarted with the gate active, distant simulation advancing and zero shore balance error.

## Five cameras at Cascade Cove

![The estuary under the timber pier](estuary-smooth.png)

[Wave from the strait](crest-smooth.png) · [Realistic](crest-realistic.png) · [Channel at the foot of the fall](channel-smooth.png) · [Underwater](window-smooth.png) · [Style replay](study.json)

The stock client opened the public Cove world at 1,024 × 576, seven chunks and a 24 FPS cap. All 26 submissions drew geometry. Within each camera Smooth, Realistic, Voxel, the geometry control and the return to Smooth used one water packet. Each camera reported a zero return delta and zero water error. The final save held 13,903,544 units at step 745. This is a functional run. The frame cap cannot establish performance.

| Estuary | First patch | Second | Third |
| --- | ---: | ---: | ---: |
| [Alpha.58 Smooth](../alpha58/estuary-smooth.png) | 13.3% | 15.2% | 21.8% |
| [Alpha.59 Smooth](estuary-smooth.png) | 13.1% | 22.0% | 19.4% |
| [Alpha.58 Realistic](../alpha58/estuary-realistic.png) | 13.7% | 13.8% | 20.0% |
| [Alpha.59 Realistic](estuary-realistic.png) | 13.0% | 22.1% | 16.7% |

Each number is the strongest ten-degree sector’s share of spatial power between 7 and 32 cycles in a 128 × 128 pixel square at (129,420), (272,410) or (135,387). Subtract the mean of RGB intensity and apply a separable Hann window before taking the Fourier transform. Opposing directions share a bin. The [geometry control](estuary-geometry.png) has only 0.23 to 0.37 levels of RMS contrast in this band against 4.96 to 6.33 for Smooth. The [return](estuary-smooth-return.png) gave the same figures. The camera positions match across versions but the water steps differ, 593 versus 586. The new creases change direction locally. The second patch still shows conspicuous stripes. There is no uniform reduction in repetition.

## Across the waterline

![From just above the water](plane-lip-smooth.png)

[Looking up from below](plane-under-smooth.png) · [Raised camera in Smooth](plane-high-smooth.png) · [Raised camera in Realistic](plane-high-realistic.png) · [All four elevations](crossing.json)

The crossing held packet 478, step 480, in the same twelve poses as [alpha.58](../alpha58/crossing.json). The water volumes differ by 1,393 out of about 13.95 million units. The run resumed for 21 steps and the final save at step 848 balanced. A wall shut off the 336 outer quads. Reopening brought back 336 and sealing again left zero.

| Screen check | Smooth | Realistic | Geometry control |
| --- | ---: | ---: | ---: |
| Raised inlet rows flagged out of 88 | 0 | 0 | 67 |
| Underwater columns flagged out of 316 | 0 | 0 | 316 |

The [previous Realistic view](../alpha58/plane-high-realistic.png) flagged two rows. Peak four-pixel change dropped from 33 to 31.33 out of 255. This is close to the threshold. In the raised Smooth view, mean RGB on the left, right and middle samples is 91.9, 95.2 and 115.1. At the lip, the middle 80% of values in the upper sample span 52.33 levels. The pale side bands have stayed away. Some nearby creases have an oily outline and the underside looks very smooth. The restored underwater view drew three grains and no violet pixels. The test for violet pixels covers the underwater views. A separate small purple square is visible at the lower right of the lip view.

Before the crossing, [upstream main](https://github.com/horizon-rust/horizon/commit/0002909688f70863bb8e4c397f78a834b4793f75) changed zombie villager cures. It did not change this water path. The stock runtime and installed libraries stayed fixed.

## Riding the wave and rowing away

![The guest watches the occupied, dry boat lift](driver-crest.png)

[Overhead](driver-seat-above.png) · [Before input](driver-before-stroke.png) · [Pull](driver-stroke.png) · [Trail](driver-wake.png) · [After release](driver-rowing.png) · [Two-player report](driver.json)

The loaded boat kept one rider, cargo 50 and no water aboard. The 49-column disturbance put 62,720 units into 13,158,031. It changed the boat’s roll without counting a stroke. Steering produced two strokes and the guest saw two blade entries. The traveller moved 6.654 blocks and turned 89.999°. The two live traces faded. The angle stayed at 1,676 milliradians after release.

A separate [read of the stopped save](clock-footprint.json) at step 925 found one boat, one rider, angle 1.6763 radians, 13,220,751 units, zero dirty columns and no water aboard. The rider’s head and the seat are visible. The overhead image also shows a thin isolated arc ahead of the bow.

## Missed capsize during drift

**The first [recovery run](drift.json) failed.** The slow charge flooded the hold with 3,072 units. All 3,072 were present after restart. Bailing returned that water and the [empty boat surfaced](drift-afloat.png) from Y 60 to 62.698. The rapid charge supplied the same 212,992 units as the slow one. It reached 858 per thousand of the capsize limit. The rider was still aboard after 20 steps. The [later view](drift-post-wave.png) shows a submerged, upright boat without a seated rider.

All four rapid samples reported zero horizontal motion. The actual positions moved from (0.301, 13.695) to (3.613, 16.212), 4.16 blocks across the burst. There is no evidence Flow rolled the boat in this run. [Stock boats](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-gameplay/src/boats.rs#L171) also have a submersion timer. The later empty seat cannot prove a capsize.

The [trial](../../../tools/flow_boats.py) now uses the same 225-step spring and 372-step start as the driver check. The operator measures successive positions with the rider aboard. Two intervals must show at most one eighth of a block of horizontal travel near the surface before the first rapid charge. Nothing anchors the boat. The charge, one-step interval, 1.14 heel limit, four wetted supports, 165° roll, passenger and click checks remain unchanged.

Since the tested nightly, upstream has changed [boat seat height](https://github.com/horizon-rust/horizon/commit/eb249bcd9a807bd528dd97189523be74e1ddd5d8), [movement bookkeeping](https://github.com/horizon-rust/horizon/commit/a3ff7c989b794a3ed18fd6820f48c37099e7ed38), [powder snow](https://github.com/horizon-rust/horizon/commit/a3c9e35b9cc53d7ac33cb36f0dabd23da5b4e72b), [paddle trigonometry](https://github.com/horizon-rust/horizon/commit/7b133dcaf7ead6eec671fe9471e9b70f7b811611) and [redstone ore contact](https://github.com/horizon-rust/horizon/commit/b96e706a49dd9ce65d3177fbaaeffc441b5188a1). They do not implement Flow’s roll test. All results here use the pinned nightly.

## Capsize and recovery after settling

[Trial revision](https://github.com/TheApple05/Flow/commit/474fc530fc5652256e3e9bb3658c3ef2e55a6ae7) · [Two clients, one server and a restart](capsize.json) · [Independent read of the save](rescue-footprint.json)

| After the fast wave | After righting and boarding |
| --- | --- |
| ![Boat inverted, rider ejected](capsize-inverted.png) | ![Boat upright with rider](capsize-seated.png) |

This run used the same installed alpha.59 client and server libraries as the [miss](#missed-capsize-during-drift). Only the test setup changed. It started with the same 13,158,031 units as the separate driver test. The earlier drifting run started with 13,286,240.

- The slow 212,992-unit pulse left 3,072 units in the [hold](capsize-flooded.png). All 3,072 survived the restart. Turning flooding off returned them to the pool. At the bottom step the empty hull rose from Y 60 to [Y 62.675](capsize-afloat.png).
- The occupied hull initially travelled 0.241 blocks between readings. The next two intervals were 0.076 and 0.089. The four rapid charges added the same 212,992 units. Heel reached 664, 776, 1,052 and 1,094 per thousand of the capsize limit. Inversion started on the third. Both clients reported 180° with boarding closed. A forced mount also failed.
- A real empty-hand click at 2.486 blocks [righted the boat](capsize-after-attempt.png). Another at 1.942 boarded it. The occupied boat [moved 5.020 blocks and turned 59.377°](capsize-rowing.png) with cargo 50 and no water aboard. The final save at step 2,269 held one boat, no dirty columns and 13,584,015 units, exactly the starting water plus both charges.

The fixed setup demonstrates recovery. It does not predict capsizes in natural surf or resolve the missed inversion in a moving berth. The dry rider is visible. A pale triangle under the bow and dark facets on the far side of the depression remain visible after boarding.
