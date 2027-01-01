# Flow 0.2.0-alpha.50 at Cascade Cove

[Gameplay source](https://github.com/TheApple05/Flow/tree/2db58b4887908c043017a7fe4754ba65f7d5a4e7/flow) · [Installation guide](../../../FLOW-GUIDE.md) · [Open the Cove](../../../FLOW-SHOWCASE.md) · [Roadmap](../../../FLOW-ROADMAP.md) · [Earlier field tests](../river/README.md)

## Source and tests

The checkpoint uses an independent copy of [the public world](../world.json) on Windows x86-64. The SDK in the mod manifest is [66610a2](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186). The target game is Horizon 26.4.1 nightly [0632bb9](https://github.com/horizon-rust/horizon/tree/0632bb989214233e82dcd837950a521c15d97d02). The [upstream ledger](../upstream.md) tracks development separately.

| Revision | SDK tests | Observation |
| --- | ---: | --- |
| [79bf201](https://github.com/TheApple05/Flow/commit/79bf201917a5a7e7a107e8754352fd646355e2f2) | 287 passed, 2 failed | The packet size assertion missed a 24-byte sea header. A comparison against single-precision rounding failed at the predecessor of 0.5. |
| [64b6d0f](https://github.com/TheApple05/Flow/commit/64b6d0fa2c378a3c5f4340fef4c0a329577ff8ae) | 288 passed, 1 failed | The two-landing packet added 19 bytes on both ocean and inland water. The optimized reference still called `roundf`. |
| [2db58b4](https://github.com/TheApple05/Flow/commit/2db58b4887908c043017a7fe4754ba65f7d5a4e7) | [289 passed, 0 failed](unit.txt) | The independent table of half-step boundaries and all other regular checks passed. The opt-in mesh benchmark has its own timing requirements. |

The [Windows probe](rounding.txt) returned 1 for `0.49999997.round()` on this toolchain. The table checks both sides of every threshold, plus 65,536 combinations of foam, motion and composition. Only tests changed inside the mod after the first run. The [renderer](../../../flow/src/shore/view.rs) still uses integer half steps. An exact tie rounds up and the previous representable input rounds down.

The [landing test](../../../flow/src/shore/codec.rs) verifies the sea header, lane mask, unchanged underlying payload, both landed positions and a bounded fallback for a full message. The shader receives the landing elevation only on the built-in Realistic curtain. Missing observations use the reserved code 255. The [material](../../../flow/assets/flow/shaders/pipeline/shore.wgsl) derives breakup from fall speed and height above that contact.

For this checkpoint the map stays at the original public hash. In the [960-chunk geography experiment](../river/README.md#what-changed-at-long-distance), the revised approach camera showed the cliff and the saved water balanced. The view from 340 blocks out still showed large dark steps in the bay.
