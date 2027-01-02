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
