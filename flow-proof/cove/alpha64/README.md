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

The [stock Windows launcher](install.json) built a client in 71 seconds and a dedicated server in 76 seconds. Both [native libraries](libraries.json) use installed source `437ce7221b58e70c89b717e4275f4c99c2303e743ac1072650a297eb5f1bbcbf` on Horizon `0632bb989214233e82dcd837950a521c15d97d02`. The [separate Visuals installation](standalone-visuals.json) is for a guest on a host without Flow.

## At the dock

| [Alpha.61](../alpha61/lake-realistic-high.png) | [Alpha.63](../alpha63/lake-realistic-high.png) | [Alpha.64](lake-realistic-high.png) |
| --- | --- | --- |
| ![Bare blue water](../alpha61/lake-realistic-high.png) | ![A diagonal color change](../alpha63/lake-realistic-high.png) | ![Continuous reflected cliff and canopy](lake-realistic-high.png) |

The [held view](coast.json) kept the same camera and water state at 1024 × 576. On the [first Smooth Auto frame](lake-smooth-auto.png) only 46 of 81 tiles were ready. The missing right bank reflected sky. Both [Smooth High](lake-smooth-high.png) and [Realistic High](lake-realistic-high.png) had all 81. The radius boundary through the water is gone in the settled views. The delay before all of the bank appears is still visible.

### Measuring the boundary

At each coordinate below, subtract the [Smooth High](lake-smooth-high.png) blue channel from [Smooth Auto](lake-smooth-auto.png) pixel by pixel. Take the median over a 7 × 5 rectangle centered four pixels above the boundary and repeat four pixels below it. Compare those two medians. Positions use a top-left origin, with x increasing to the right and y down. [Alpha.63 Auto](../alpha63/lake-smooth-auto.png) and [High](../alpha63/lake-smooth-high.png) use the same locations.

| Boundary at (x, y) | Alpha.63 absolute difference | Alpha.64 absolute difference |
| --- | ---: | ---: |
| 424, 398 | 32 | 0 |
| 512, 375 | 23 | 0 |
| 640, 385 | 20 | 0 |
| 700, 415 | 22 | 3 |
| 820, 476 | 19 | 0 |
| 890, 511 | 19 | 1 |

At x 700, the current Auto frame differed from High by 37 levels above the boundary and 34 below it, where part of the bank had yet to appear. The difference between sides is three. The table measures a local jump and does not imply agreement across the entire image.

| [Temporary wall](lake-marker.png) | [All 49 blocks removed](lake-cleared.png) |
| --- | --- |
| ![Red reflection](lake-marker.png) | ![Returned forest reflection](lake-cleared.png) |

Under the wall, mean RGB at x 473–536, y 300–335 changed from 76/97/112 to 77/64/80 and back to 77/98/112. The control at x 570–623, y 300–335 stayed within one level in each channel. The client read air again at the site.

## Camera returns and the stock host

All five Smooth returns preserved submitted geometry counts. The spring advanced 27–28 steps after each hold. Returning from the [creek](creek-smooth-auto.png) and [lagoon](lagoon-smooth-auto.png) to the Cove gave zero water error. The save held 13,945,304 units at step 1,176. The channel under the leaves still has angular edges. The repeating pattern in the lagoon remains visible.

[Flow Visuals joined the stock host](client-only.json) and cycled through Smooth, Realistic, Voxel, Off and Smooth without changing the 800 stored units. Opening the gate produced 128 wet cells including 25 downstream. The [exposed side](visuals-guest-1-smooth.png) still has a visible join at the next layer. This case checks a client-only installation. The host ran ordinary Horizon water.

## Two openings at the village

[Two clients on one dedicated server](dedicated.json) opened and closed the dam twice. The first opening showed 20 spill faces on one client and 26 on the other. Their downstream readings differed at first, 147 and 165. Both read 298 at the first close, 768 on reopening and 866 at the final close. The dam held 4,488 units in total at every check.

| [First opening](sluice-1-near.png) | [Second opening](sluice-3-near.png) |
| --- | --- |
| ![Water over the sill](sluice-1-near.png) | ![Second surge over the bank](sluice-3-near.png) |

The square of bright foam visible on [alpha.63](../alpha63/sluice-3-near.png) did not appear in either frame. Across 86 × 71 pixels starting at (402, 319) and (397, 256), the counts with all three RGB channels at least 200 were 1,019 and 249 on alpha.62, 0 and 464 on alpha.63 and 0 and 0 here. Water was advancing while the cameras sampled. This only describes those frames. Some exposed faces still look like straight panes of glass, and the lower pool has a repeating pattern.

The [boat at the far bank](sluice-4-far.png) moved 7.8125 blocks downstream. The two clients left and rejoined. On server restart, the boat was at the same x and z as the reconnect, within a millionth of a block vertically. The shore had taken 143 distant steps. Its balance error was zero both on reconnect and after restart, with 14,072,244 units stored at step 2,724. This test used an unoccupied chest boat. The rider and recovery checks are separate.
