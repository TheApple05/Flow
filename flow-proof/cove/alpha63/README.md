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

The next checks use the stock launcher on Windows, the same five camera returns, the wall at Mirror Lake and the paired views of the dam.
