# Cascade Cove · alpha.58

[Source `21f5a8a640ca78f52e2170d42346a52246899590`](https://github.com/TheApple05/Flow/commit/21f5a8a640ca78f52e2170d42346a52246899590) · [Alpha.57](../alpha57/README.md) · [Roadmap](../../../FLOW-ROADMAP.md#next-playable-goal) · [Horizon revisions](../upstream.md)

## The player, the wave and the boat

A wave produced ten false strokes on [alpha.57](../alpha57/driver.json). The [recovery camera](../alpha57/rescue-seated.png) also showed a green sheet above a dry rail. The [separate continuation](../alpha57/rescue.json) measured about 0.737 blocks from the keel to the uncut gauge surface.

- The [server](../../../flow/src/craft.rs) checks the first controlling passenger against the [direction flags](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/network/remote/tick.rs#L354-L362) sent on [input changes](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/network/remote/player_state.rs#L106-L116). The [player input event](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/network/lan/mod.rs#L1131-L1141) updates transient state. Release and logout clear the entry. The wake still uses travel when the driver is coasting. A stroke also needs a held direction and consecutive accepted motion.
- [Blade contacts](../../../flow/src/shore/keel.rs) now remember the direction of the pull when the blade entered. The reflection spreads aft and sideways. The newest four contacts fit inside the same shader buffer. When the angle stops, the guest eases the blades toward the [stock rest pose](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/entities/boats/mod.rs#L2087-L2101).
- The visible surface approaches the timber over 0.6 blocks. The dry rail correction fades as water fills the hull or a breaking crest covers it. It leaves the volume ledger and the locally controlled rider in place.

## A narrower offshore crest

[Second-order Stokes waves, section 2](https://svn.oss.deltares.nl/repos/xbeach/Courses/DSD_2017/00_software/XBeach/literature/Daly_2009_Low%20Frequency%20Waves%20in%20the%20Shoaling%20and%20Nearshore%20Zone%20A%20Validation%20of%20XBeach.pdf#page=24) add a harmonic at twice the incident frequency. In [Flow’s offshore mesh](../../../flow/src/shore/offshore.rs), each travelling sine with phase `φ` and amplitude `a` receives the deep-water correction `0.5 k a² (2 sin² φ − 1)` where resolved. The extra term averages to zero over a full cycle before the existing height limits. It fades in shallow water and at coarse spacing, vanishes for non-propagating components and leaves the solved boundary intact. The same vertices determine the waterline and the visible surface. The server retains its original flux calculation.

[Dupuy and Bruneton](https://liris.cnrs.fr/Documents/Liris-5812.pdf) use horizontal compression to concentrate whitecaps. Flow has a height grid at this distance. Its [shader](../../../flow/assets/flow/shaders/pipeline/lagoon.wgsl) estimates a crest from elevation and converging slopes. The pale cap is an optical estimate. Only the local solver measures entrained air. At the edge of the survey, [the adjoining water](../../../flow/assets/flow/shaders/pipeline/inland.wgsl) reduces the sky reflected by unresolved facets and lets the fogged terrain show through beneath the surface.

## Build record

Flow tree `7e27c82f3322e11a0bc17dea92fe4880c5042186` · SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186` · Stock Horizon `0632bb989214233e82dcd837950a521c15d97d02`

The [initial source](https://github.com/TheApple05/Flow/commit/746d9af743be484068af3cf7cfd631b287ec255f) compiled both new shaders. The new rail test inferred a 64-bit offset for a 32-bit position. The pinned commit types that sample explicitly. Upstream [queue tooling](https://github.com/horizon-rust/horizon/commit/9bce52257f271ad3c297b1f00485dc645f0a70cc) changed during the check. It has no runtime effect.

[323 optimized tests passed](tests.txt) with one isolated profile skipped. These include no-input drift, blade direction, the dry rail, crest height and the mean over a whole wave.

| [Verified archives](packages.json) | Bytes | Source members checked | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 475,110 | 83 | `62a41a3a5c60b314d8225837e7ad5ecd860739b085e4e807068620c48f17ec48` |
| [Flow Visuals](visuals.json) | 148,918 | 23 | `ce1196d94c916e6a902486ed3a40e1b21601cd0c1436775991a1ce3fc45549b6` |

The six public API layouts match [alpha.57](../alpha57/packages.json). These are unsigned native mods. Use a disposable world.

The [unmodified Windows x64 launcher 0.2.178](install.json) compiled Flow on 26.4.1 nightly `0632bb989214233e82dcd837950a521c15d97d02`. The client took 69 seconds and the dedicated server 76 seconds on the prepared toolchain. Both contain only Flow. [Both native library hashes](libraries.json) matched disk, and both manifests identify the same installed source `406889618907c187cee453a9f6d576e5ee0e168514e0e55022a79ae752fbdbfc`.

## In game at Cascade Cove

![Looking through the rocks at the open sea](crest-smooth.png)

| View | Earlier alpha.54 | Alpha.58 |
| --- | --- | --- |
| Wave face | ![Previous wave face](../alpha54/plane-lip-smooth.png) | ![Translucent wave face](plane-lip-smooth.png) |
| Guest at the boat | ![Previous waterline](../alpha54/crest.png) | ![Waterline along the wood](driver-crest.png) |

The cameras match. The boat drifts and the waves continue between captures.

The [five views](study.json) use the same world, positions, targets, clear noon, high quality, seven chunks and 1024 × 576 window as [alpha.57](../alpha57/study.json). The 24 fps cap is for inspection. It says nothing about throughput. The live server stopped at different wave phases between builds. Each row below holds one packet while the client cycles through the available materials.

| View | Server step | Held packet | Smooth quads, first and return | Water error | Supply steps on resume |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Curtain](curtain-smooth.png) | 198 | 196 | 2,239 | 0 | 28 |
| [Channel](channel-smooth.png) | 329 | 328 | 2,465 | 0 | 28 |
| [Crest](crest-realistic.png) | 461 | 460 | 2,444 | 0 | 28 |
| [Estuary](estuary-smooth.png) | 593 | 592 | 2,195 | 0 | 28 |
| [Window](window-smooth.png) | 724 | 724 | 2,236 | 0 | 28 |

All 26 views drew water. The return check compares submitted geometry counts. Turning wetness off in the channel removed 290 quads. The save reached step 753 with 13,742,120 units. The [Realistic estuary](estuary-realistic.png) still shows repetitive diagonal ripples.

## A wave cannot row a boat

| Guest on a dedicated server | Blades entering | Active trails | Hull cells | Lagoon |
| --- | ---: | ---: | ---: | ---: |
| [Resting](driver-before-stroke.png) | 0 | 0 | 12 | 1 |
| [Turning](driver-stroke.png) | 2 | 2 | 13 | 1 |
| [Gliding](driver-wake.png) | 2 | 2 | 14 | 1 |
| [After release](driver-rowing.png) | 2 | 0 | 16 | 1 |

A [half-loaded chest boat](driver-seat-above.png) with one driver rode the same 49-cell addition as before. The [server counters and guest view](driver.json) recorded zero strokes and zero blade contacts before steering. The keel moved between Y 62.410 and 62.526 across ten samples. [The earlier camera](driver-crest.png) kept its fixed reference point while the boat moved freely. The gauge sampled at Y 63.267 after the wave. The gunwale is visible and the bilge stayed dry.

The boat travelled 3.975 blocks and turned 79.998°. At release and again at the last reading, the server reported two strokes and 1,035 milliradians. The [independent save read](clock-footprint.json) at step 889 found one boat with a paddle angle of 1.0353 radians. Water stored at step 870 and on disk was exactly 13,158,031 + 62,720 = 13,220,751 units with no unresolved cells or water aboard.

## Following a wave through the waterline

The [crossing](crossing.json) held step 480 and packet 478 for twelve material and camera combinations. From [below](plane-under-smooth.png) to [water level](plane-level-smooth.png), the lip and the [high view](plane-high-smooth.png), each drew 336 offshore quads. Opening, blocking, reopening and closing the inlet yielded 336, 0, 336 and 0. Supply resumed for 21 steps. Switching particle density from all to minimal and back gave 2, 0 and 2 grains with zero violet pixels in those three window captures.

| Inlet | Smooth | Realistic | Geometry control |
| --- | ---: | ---: | ---: |
| Rows with a four-pixel jump ≥ 32 of 255, out of 88 | 0 | [2](plane-high-realistic.png) | 67 |
| Median of the largest jump in each row | 15.17 | 15.50 | 84 |
| Columns with an underwater jump ≥ 32 of 255, out of 316 | 0 | 0 | 316 |
| Median of the largest underwater jump in each column | 2.33 | 2 | 148.67 |

The two flagged Realistic samples are at pixel (406, 339) and (148, 399). The largest jump was 33. [Alpha.57](../alpha57/crossing.json) had no flagged Realistic rows. That local regression remains visible in the numbers.

The broad pale bands at the edges of the [previous inlet](../alpha57/plane-high-smooth.png) have gone. In the high view, mean RGB intensity across rows 337–348 at x=20–160 fell from 171.9 to 91.9. At x=853–953 it fell from 149.5 to 95.2. The centre at x=425–596 stayed close at 115.8 and 114.9. At the lip the middle 80% of pixel intensities across x=427–633 and y=279–329 spans 101–152, up from 112–133. Camera, weather, time, packet **number** and terrain match. The wave states differ slightly at that step, with 13,948,171 units in this run and 13,954,938 previously. Both balance exactly.

## Water through the dam

[Two players and the dedicated server](gates.json) agreed on 4,488 eighths in the reservoir test and 800 in the separate tank at every observation. The dam passed 165, 314, 783 and 893 eighths downstream at the four samples. The boat moved 7.8125 blocks downstream and turned 1.906°. The guest rejoined, both players returned after restart and the Cove advanced in the distance with zero balance error.

| Camera | Closed | First opening | Final closure |
| --- | ---: | ---: | ---: |
| Near | [0](gates-sluice-0-near.png) | [28](gates-sluice-1-near.png) | [58](gates-sluice-4-near.png) |
| Far | 33 | [68](gates-sluice-1-far.png) | [57](gates-sluice-4-far.png) |

These are enhanced inland quads for the whole viewport. The fallback count was zero. Both cameras again recorded zero nearby falling faces. The water moves but the gate looks like a flat blue wall. The solver [transfers whole eighths](../../../flow/src/hydraulics.rs) and [writes ordinary water levels](../../../flow/src/world.rs). The [falling-water index](../../../flow/src/terrain/falls.rs) only accepts stock falling states. The gravel front and its regular light pattern still need work.

## One recovery run with the same boat

[Full sequence](capsize.json) · [Stopped save](rescue-footprint.json)

1. The slower 212,992-unit pulse left 3,072 units aboard. The save and reloaded boat agreed. Bailing emptied the boat and it [resurfaced](capsize-afloat.png) from Y 60.012 to 62.692.
2. A second 212,992-unit pulse, with one step between charges instead of six, ejected the rider. Both clients reported [180° roll](capsize-inverted.png) and boarding disabled. The red message in the [first interaction](capsize-attempt-click.png) is the expected rejection of a mount command while inverted. The subsequent empty-hand use at 1.346 blocks produced a 19° recovering hull and then an upright hull.
3. A second use at 1.848 blocks reboarded the boat with 50% cargo and a dry bilge. It [turned 59.50° and travelled 5.225 blocks](capsize-rowing.png). The final reading and the stopped save both contained exactly 13,179,008 + 425,984 = 13,604,992 units.

| [After reboarding](capsize-righted.png) | [Seated](capsize-seated.png) |
| --- | --- |
| ![Passenger back in the boat](capsize-righted.png) | ![Water at the bow](capsize-seated.png) |

The [previous green sheet](../alpha57/rescue-seated.png) across the rider’s face is absent in this capture. The waterline still cuts a triangle across the bow. The keel was at Y 62.523 and the nearby gauge read 63.189. This visit had a different berth and crest.

The public prerelease remains [alpha.50](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.50). The above tests cover standalone gameplay on the named Windows nightly. Timed performance, a cold installation, additional GPUs and Visuals-only gameplay remain unverified on this build.
