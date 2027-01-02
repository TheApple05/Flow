# Mirror Lake and the dam

[Roadmap](../../../FLOW-ROADMAP.md) · [Source used for both packages](https://github.com/TheApple05/Flow/tree/4005681e0237c5e9f7447bcad5edbad5127737e5/flow) · [Previous camera run](../alpha62/README.md) · [Horizon revisions](../upstream.md)

## What changed

The [alpha.62 dock view](../alpha62/lake-realistic-high.png) showed the reflection in just one corner. Server time was held so that each style would see the same water. That also stopped the client from finishing the far bank. Removing a wall during the scan [left a gap](../alpha62/lake-cleared.png).

The client can now finish reading already loaded terrain while the server holds the water still. It normally reads up to two 16 × 16 chunks per client tick. When a single edit changes two chunks already on screen, both can return immediately while the queue advances by one chunk. The shader fades toward missing terrain. It still uses a height and color approximation for trees and cliffs.

At the [village dam](../alpha62/sluice-3-near.png), an impact could fill a whole block with white. Smooth and Realistic now interpolate foam between nearby wet cells on similar levels. A higher sheet cannot deposit its visible foam on a pool below it through this sampling step. The extra field reserves 4,368 bytes. Quiet water skips the upload once the last disturbance falls below the cutoff.

The simulation owns the water volume and transport. These changes affect presentation on the client.

## Verification

[All 335 regular tests](tests.txt) passed with warnings treated as errors. The separate profiler is excluded from that total. The composed inland shader passed Naga validation with a 44,572-byte SPIR-V module. [The archive check](packages.json) compared the entries below with the source tree `fe528955a75b08e7a6207da3e2ea6d26d30409d0` and the six public layouts with [alpha.62](../alpha62/packages.json).

| Native archive | Source files | Bytes | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 85 | 494,044 | `e3b9282ce89b5e3166d57a379bb29942e1ce65eab9b6dc673a83f9e60c6a8c57` |
| [Flow Visuals](visuals.json) | 24 | 164,932 | `bc7f8434309f27f15e91b26981b2722579493c0055eb869d50b64fd73f16bde9` |

The [stock Horizon launcher](install.json) built the client and dedicated server on Windows in 70 and 76 seconds respectively. Both [optimized native libraries](libraries.json) use the installed source digest `99a8f31b2b5c63d818a1b64ba7409b4233d9329035295b442692937861405f47`. The [separate client-only install](standalone-visuals.json) is for a guest joining a stock host.

## Same dock and wall

| [Previous Smooth Auto](../alpha62/lake-smooth-auto.png) | [Smooth Auto](lake-smooth-auto.png) | [Smooth High](lake-smooth-high.png) |
| --- | --- | --- |
| ![Previously missing bank](../alpha62/lake-smooth-auto.png) | ![Trees and cliffs on the first view](lake-smooth-auto.png) | ![Blue area moves with detail range](lake-smooth-high.png) |

The [camera run](coast.json) kept the five return counts unchanged. The lake had 70 of 81 tiles on its first frame and all 81 on the next two. The previous counts were 1, 2 and 3. The saved Cove had 13,770,822 units at step 1,169. No balance error was reported on return.

| [Before](lake-realistic-high.png) | [Red concrete](lake-marker.png) | [Cleared](lake-cleared.png) |
| --- | --- | --- |
| ![Water below the cliff](lake-realistic-high.png) | ![Wall and reflection](lake-marker.png) | ![Reflection after clearing](lake-cleared.png) |

The reflection responded to the 49 blocks. Mean RGB in the water at x 473–536, y 300–335 went from 77/98/111 to 77/64/78 and back to 78/99/112. The same rows to its right, x 570–623, stayed within one level per channel. The wall cleared to air and the large gap was gone. Two other tiles were absent at the final observation.

A separate defect remains. At x 424, 512, 640, 700, 820 and 890 the change in distance from 12 to 16 blocks moved a diagonal boundary. Just outside the shorter range, the median blue channel was 20–32 levels lower. The same samples four pixels inside the boundary were within two levels of the longer range. The detailed bank uses a water map color as a fallback when a bed sample is missing. The distant view uses black and a different tint.

## The second opening

[Both clients and a dedicated restart](dedicated.json) passed, with 20 and 24 spill faces on the first opening. The boat went 7.8125 blocks downstream. [The first opening](sluice-1-near.png) had no bright patch on the gravel. It returned during the [second opening](sluice-3-near.png). In that 86 × 71 area at x 397, y 256, 464 pixels reached 200 or more in every RGB channel. The game was live at different steps, so this is a defect observation and the counts are sensitive to timing.

This candidate stays in development. The stock-host guest, quiet measurements and movie move to the next candidate.
