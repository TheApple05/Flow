# Ripples in moving shallows

[Roadmap](../../../FLOW-ROADMAP.md) · [Previous run](../alpha64/README.md) · [Source](https://github.com/TheApple05/Flow/tree/6bd41d273d933d8c0b082d9036d5eda9c26fd277/flow) · [Horizon revisions](../upstream.md)

At the lagoon the sloping highlights in [the earlier Smooth view](../alpha64/lagoon-smooth-auto.png) form regular bands. At the creek the surface barely catches the light. Both locations draw with the [ordinary water shader](https://github.com/TheApple05/Flow/blob/6bd41d273d933d8c0b082d9036d5eda9c26fd277/flow/assets/flow/shaders/pipeline/inland.wgsl). The separate shader named `lagoon.wgsl` draws the simulated shore in the central Cove.

## What changed

The client already estimates the current from differences in height between connected water cells. A flat river can still be calm under a tree. The new shader gets both signed components of that current along with the skylight in the existing buffer. It blends the neighboring flow at an edge. Waves travelling in opposite directions keep their own phases as the current changes. Those small waves affect the reflected light. The server still determines the amount of water and how it moves.

The [clear shallows study](https://github.com/tuzuminami/symplect3d/blob/965b58fdc5f9a11b504c71fb19c48c7b47b3b346/examples/clear_water.rs) combines slopes from several directions. Its [caustics](https://github.com/tuzuminami/symplect3d/blob/965b58fdc5f9a11b504c71fb19c48c7b47b3b346/src/caustics.rs) trace refracted sunlight down to the bed. Flow keeps its existing approximation for light on the floor. For surface reflections, four crossing wave trains bend with the broader motion. Their speeds follow the [gravity wave dispersion relation](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-1-effective-water-simulation-physical-models). The shortest train fades as the pixel footprint grows. Integer wave counts preserve the 256-block coordinate wrap. Using the actual surface position for the fractional part keeps the packed material flags from making small ripples jump.

Mirror Lake uses a different path. Each 4 × 4 group now stores the highest obstacle in its enclosing 8 × 8 area and 16 × 16 chunk in two spare values. A rising reflection ray crosses the largest square that lies entirely below it. The detailed check still visits a column if even a single leaf or fence post could intersect the ray. The buffer size and the far limit stay the same.

## Verification

[All 337 regular tests](tests.txt) passed with warnings treated as errors. The profiler runs separately. Naga validated the composed shader and emitted 51,584 bytes of SPIR-V. The [archive comparison](packages.json) checked the contents against source tree `ac5e1a43ea961ffd7c9384a8b1006db4c4e50e3f`. The public API layouts still match [alpha.64](../alpha64/packages.json).

| Native archive | Source files | Bytes | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 85 | 497,299 | `b8c5bfc0c72740fd1813b01c0f5c23d47ab27298ff99d550440ab1caec7e97c3` |
| [Flow Visuals](visuals.json) | 24 | 168,194 | `e006c3a0dc9434073ce5643a69f087982d8853b202ff9851af3144815197bc73` |

The [unmodified Windows launcher](install.json) compiled both the full client and dedicated server on 26.4.1 nightly `0632bb9`. The [two optimized libraries](libraries.json) have different binary hashes and share one installed source digest. The launcher reported no omitted mods or trial builds. These receipts show what was installed. Each live check verifies the library hashes before opening the world.
