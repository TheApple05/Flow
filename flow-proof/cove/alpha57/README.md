# Cascade Cove · alpha.57

[Flow source](https://github.com/TheApple05/Flow/tree/d2b44c543af08a1991e29af22ba355dcc20f734c/flow) · [Previous build](../alpha56/README.md) · [Roadmap](../../../FLOW-ROADMAP.md#next-playable-goal) · [Horizon versions](../upstream.md)

## A moving boat with stationary paddles

On [alpha.56](../alpha56/driver.json) the passenger steered a half-loaded chest boat 3.079 blocks. The guest reported zero paddle entries. The [save reader](../../../tools/flow_water_check.py) now includes each boat's rowing angle. Reading the [same file](../alpha56/clock-footprint.json) produced [the same SHA-256 and all previous measurements](prior-save.json), plus a saved angle of 0 radians.

When [Horizon](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/network/lan_vehicles.rs#L923-L940) accepts a network driver's movement, it updates position and leaves velocity at zero. Echoing the displacement back to the driver as velocity could plunge the boat underwater. The same logic remains on [upstream main](https://github.com/horizon-rust/horizon/blob/0f2b8ef38ea4c5fe50c5480be624a980ca485dd6/crates/horizon-client/src/game/network/lan_vehicles.rs). The changes to [other vehicle seats](https://github.com/horizon-rust/horizon/commit/1532601d59ec4ae85784abcad51ff93e6b26d634) and [seat height](https://github.com/horizon-rust/horizon/commit/eb249bcd9a807bd528dd97189523be74e1ddd5d8) leave this path intact.

[Flow](../../../flow/src/craft.rs) measures accepted horizontal travel over two consecutive solver samples with the same driver and vehicle. It rejects jumps over a block in one tick. Only the wake and the rowing cadence use this estimate. Driver input, vertical speed and the forces that support the hull keep their existing sources. The new samples and counters are transient. A coast or drift can still move the paddles because travel is a proxy for effort.

The [paddles](../../../flow/src/shore/hulls.rs) reach forward and alternate. The [solver](../../../flow/src/vessel.rs) and the [guest](../../../flow/src/shore/keel.rs) use the same point outside the rail and check the local water independently. A low ridge can rise on the advancing side. The [water shader](../../../flow/assets/flow/shaders/pipeline/lagoon.wgsl) masks the dry interior and varies the angle and spacing of the smallest ripples.

## Build and installation

[Source `d2b44c543af08a1991e29af22ba355dcc20f734c`](https://github.com/TheApple05/Flow/commit/d2b44c543af08a1991e29af22ba355dcc20f734c) · Flow tree `1d4b19343d86687a065becf77076a9c2895488ae` · SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186`

[318 optimized tests passed](tests.txt). The four additions cover interrupted driver history, blade reach, an occupied boat with zero velocity and the advancing side of the bow. The isolated profile was skipped.

| [Verified archives](packages.json) | Bytes | Source members checked | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 470,896 | 83 | `bdcecccb603f7aa0b7ae73cf137cb6cc3da40c3440754bc4aac8c321f85fd43d` |
| [Flow Visuals](visuals.json) | 147,847 | 23 | `e642f1db01e1b6b4a7ee8f1bdab1a8985b3eb547693bd74990bd620921a7f79f` |

All six public API layouts match [alpha.56](../alpha56/packages.json). The packages contain unsigned native code. Use a disposable world and your own trusted copy of the launcher.

[Unmodified Horizon Launcher 0.2.178](install.json) built one Windows x64 client and one dedicated server on 26.4.1 nightly `0632bb989214233e82dcd837950a521c15d97d02` from the unpacked Flow archive. The prepared stock toolchain took 72 and 77 seconds respectively. [Both library hashes](libraries.json) matched the installed files. The two manifests agree on installed source `03adb2a7ecca57d59096c5c4cb4d72a33b8d133fa15ef79470c982a76c1ced83` and include only Flow.

## A wake the second player can see

[Driver and guest log](driver.json) · [Independent read of the closed save](clock-footprint.json) · [Driver test](../../../tools/flow_boats.py)

| Guest view | Wet entries recorded | Recent contacts | Effect |
| --- | ---: | ---: | --- |
| [Before rowing](driver-seat-above.png) | 11 | 1 | A white ring already sits beside the rail |
| [After the first turn](driver-stroke.png) | 14 | 3 | Broken white reflections behind the paddle |
| [Recovery](driver-wake.png) | 15 | 4 | Water continues moving at the old position |
| [Following the hull](driver-rowing.png) | 19 | 1 | A thin bright line traces the hull |

The [stationary guest camera](driver-before-stroke.png) follows the same part of the water through the first turn and recovery. The [original berth](driver-crest.png) uses the earlier camera coordinates. The boat drifted to a different part of that frame. The old [cyan patch](../alpha56/driver-rowing.png) is absent in the new following view. That view moves with the boat, so the background differs.

**False strokes are still a failure.** The guest saw more contacts during steering. The server also counted three wet strokes after boarding and ten by the end of the shallow wave, before the first steering key. It counted 19 by the last follow view. The current check proves that a moving hull can now produce a visible wake. It also demonstrates why travel alone cannot identify a stroke. A wave can move a seated player who has both hands off the controls. The [seat view](driver-seat-above.png) shows this and the artificial white outline around the boat. Gate the stroke on the controlling player's input, keep passive displacement, and break up the round mark behind the blade.

The ten height readings span 62.426–62.526 blocks. One player stayed in the dry, half-loaded chest boat through 6.698 blocks of travel and 79.83° of turning. The fixed volume addition was 49 × 1,280 units. Storage went from 13,158,183 at step 372 to 13,220,903 after the wave. It stayed there through steering and the stopped save at step 862. The file had one boat, no floodwater aboard, no dirty cells and a rowing angle of 3.949 radians.

## Where the sea still goes flat

[Five cameras](study.json) · [Inlet and waterline](crossing.json) · [Previous cameras](../alpha56/study.json)

[The fall](curtain-smooth.png), [channel](channel-smooth.png), [mouth](crest-smooth.png), [estuary](estuary-smooth.png) and [underwater window](window-smooth.png) used the same poses as alpha.56 at 1024 × 576, seven chunks and a 24 FPS cap. The 26 views used one held packet per camera. Restoring each original mode returned the same quad count. The feeder advanced another 28 steps at every stop and the water ledger balanced. The server steps were 178, 309, 441, 573 and 703. The phases differ from alpha.56, so these are camera comparisons only.

The [realistic mouth](crest-realistic.png) shows short, broken reflections but the [estuary](estuary-smooth.png) still has repeating ribs in the foreground. The [low view](plane-lip-smooth.png) shows a broad round wave. From [slightly above](plane-high-smooth.png) its face loses definition and a pale strip appears on each side. A triangle also shows at the left of the [submerged view](plane-under-smooth.png).

Opening, blocking, reopening and closing the inlet drew 336, 0, 336 and 0 offshore quads respectively. At server step 480, packet 478, the two shaded modes each had zero rows over the join threshold out of 88 in the high view. The geometry control had 67. Underwater, median jumps were 2.33 and 2.00, with no columns over the threshold out of 316. The control had 316. The feed resumed for 21 steps. A small step across the join can still be part of a broad bright strip. The underwater center sample also misses the left triangle.

## Capsize and a missed approach

The [slow pulse](capsize.json) put 3,072 units in the [loaded hull](capsize-flooded.png). Reopening retained all 3,072. Bailing returned them to the surface and the empty hull resurfaced from 60.012 to 62.682. With capsize enabled the rapid 212,992-unit pulse [turned the boat over](capsize-inverted.png) and ejected the passenger. Both clients reported a 180° roll and boarding disabled. The inverted hull refused a mount.

The first attempt to approach with an empty hand **stopped before the click**. The boat was steady vertically but still travelling 0.078 blocks per tick horizontally. It passed out of reach during the [approach](capsize-attempt-approach.png). The measured distance was 3.511 blocks, beyond the 3.1 limit. The harness now checks horizontal speed before moving the player. It keeps the same reach, empty hand, click and response checks.

### Recovery on the same package

The [continuation](rescue.json) copied the world stopped immediately after the missed approach. Its shore file has SHA-256 `48fd00ef6f0cb8621486ffe3b422a741bff747df26c08bb8771860eccec8a42e`. The [test driver](https://github.com/TheApple05/Flow/blob/b75162f2063b41c800c15a6165dad91a1855f300/tools/flow_boats.py) waited for horizontal and vertical motion within bounds. The first sample after restart met both. The client and server libraries were unchanged. No part of the first wave or capsize was replayed.

The [boat was still inverted](rescue-inverted.png) at 180°. An empty-hand click at 1.822 blocks [righted it](rescue-after-attempt.png). The next click at 2.420 blocks boarded it. The player then [steered](rescue-rowing.png) 5.362 blocks through 59.44°. Cargo stayed at 50%, the bilge was dry and storage stayed at 13,914,868 units, exactly 13,701,876 plus 212,992.

**The dry boat still looks partly submerged.** The [seated shot](rescue-seated.png) shows a sharp green shape below the chest. The gauge cell reported 63.260 and the keel was at 62.523. That puts the uncut surface about 0.174 blocks above the 9/16-block rail. The driver controls the hull height and the server conserves the water. The visible surface near the rail needs to follow both.

## Two gate cycles in the village

Both observers measured 165, 314, 783 and 893 eighths downstream. The [server](gates.json) retained all 4,488 eighths, the test basin retained 800 and the other chest boat travelled 7.8125 blocks downstream. The guest rejoined. Both players returned after a full restart. The distant Cove continued with zero balance error.

| Camera | Before opening | [First spill](gates-sluice-1-near.png) | After second closure |
| --- | ---: | ---: | ---: |
| [Near](gates-sluice-4-near.png) | 0 | 28 | 58 |
| [Far](gates-sluice-4-far.png) | 33 | 39 | 51 |

Counts are enhanced inland quads drawn in the whole view. The fallback count was zero. The renderer reported zero nearby waterfall faces at first spill. Those counts alone cannot identify which path drew the vertical sheet in the open gate. The sharp cyan edges and the regular pattern on the flooded grass still need work.

The public prerelease remains alpha.50. No frame-time comparison, cold install or additional hardware result is claimed here.
