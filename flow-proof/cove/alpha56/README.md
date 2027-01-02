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
