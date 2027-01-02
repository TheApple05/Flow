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
