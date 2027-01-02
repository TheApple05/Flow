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
