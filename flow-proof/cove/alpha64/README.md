# A continuous bed at Mirror Lake

[Roadmap](../../../FLOW-ROADMAP.md) · [Previous run](../alpha63/README.md) · [Source](https://github.com/TheApple05/Flow/tree/f21fe1795f9161b8de0e403f40080f901ed711f7/flow) · [Horizon revisions](../upstream.md)

At the dock the blue strip across the water moved when the local detail radius changed. The near surface used the water block’s color for an unknown bed. The distant sheet treated the same bed as black. Both now read the same rock, soil, light and biome from loaded columns. The bed and biome colors each use 16 bits, with six for green and five each for red and blue. This fits into the existing two values for a wet column. The other two values still hold the canopy.

The [clear water study](https://github.com/tuzuminami/symplect3d/blob/main/docs/images/examples/clear-water.jpg) shows how surface motion should bend the view of an object below it. Here the bent ray samples a bed color where it lands, including across the former radius boundary. Horizon supplies opaque depth. A column color cannot reproduce every detail of a submerged texture or an entity.

At the dam, one sloping water cell could contribute three times to the same white patch. The shader now uses the strongest of those indications of entrained air, varies it across the moving surface and accounts for the thickness above the gravel.

## Verification

[All 336 regular tests](tests.txt) passed with warnings treated as errors. The profiler runs separately. Naga validated the composed shader and emitted 48,556 bytes of SPIR-V. The [archive comparison](packages.json) checked the contents against source tree `85d6f3560f8397c8aa6a0e19041f512e77f11409`. The public API layouts still match [alpha.63](../alpha63/packages.json).

| Native archive | Source files | Bytes | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 85 | 495,867 | `4e45e2d81b38d2ec20f0240295b4c6665b174bb8760f0605488d81f9cc6b0c6c` |
| [Flow Visuals](visuals.json) | 24 | 166,762 | `3432d4f40d0d46478ab71ca081009a57d60a1658b17b9eafaf2d1644ecb3daaa` |
