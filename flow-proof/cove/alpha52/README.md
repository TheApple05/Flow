# Cascade Cove · alpha.52

[Source](https://github.com/TheApple05/Flow/tree/ca19ada4abd9c0546f525611860ccf09c46280d8/flow) · [Tests](unit.txt) · [Earlier alpha.50 captures](../alpha50/README.md) · [Roadmap](../../../FLOW-ROADMAP.md)

Three questions guide this build. Can a dam turn a boat as well as carry it? Can a passenger sit inside an upright hull without the water surface cutting through the seat? Can a swimmer see a softer transition at the waterline, without the violet squares under the cliffs?

## Reproducing the build

The candidate is `ca19ada4abd9c0546f525611860ccf09c46280d8`, including the [shared edge correction](https://github.com/TheApple05/Flow/commit/7f8d25816f8c2842bee39e5b22b9582e22081628). Its `flow/` tree is `16ba338d576685db503f20f66671b8ab15fc8818`. Use [the rebuild instructions](../../../FLOW-GUIDE.md#rebuild) with [SDK 66610a2](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186). The gameplay comparison uses Windows x86-64 and unmodified Horizon 26.4.1 [0632bb9](https://github.com/horizon-rust/horizon/tree/0632bb989214233e82dcd837950a521c15d97d02). [Newer upstream changes](../upstream.md) are tracked separately.

| Revision | Regular tests | What happened |
| --- | ---: | --- |
| [fda7e18](https://github.com/TheApple05/Flow/commit/fda7e1880c7bea8d844ac0a6204dc33e38a0c038) | 297 passed, 1 failed | All four [current tests](unit.txt#L55-L58) passed. A hull contact test found different heights at a shared edge. |
| [ca19ada](https://github.com/TheApple05/Flow/commit/ca19ada4abd9c0546f525611860ccf09c46280d8) | 299 passed | The [seam](unit.txt#L153) and [grains](unit.txt#L121) passed. The separate mesh timing test was skipped in both runs. |

The first fixture assigned heights 3.17 and 3.20 to the same corner. The corrected test evaluates both tiles on one sloping plane, checks both shared endpoints and compares 17 samples along the edge for each of three directions of lean. The tolerance is still 0.00001 blocks. The grain test checks wet boundaries and motion on a new water update. A second render of the same update must leave positions unchanged. The [composed shoreline shader](../../../tools/flow_shaders.py) also compiled to SPIR-V with Naga.

## Archive checks

The [package comparison](packages.json) checks each archive’s file list and compares the packaged sources and assets with the build inputs after normalizing line endings. It also parses the generated metadata. Both native libraries compiled. The [gameplay mod](check.json) includes 82 source and asset files, the API layouts and the usage record. [Visuals](visuals.json) contains 23 files prepared by [the client-only generator](../../../tools/flow_visuals.py) and the usage record. Visuals leaves the server and its water alone.

| Archive | Bytes | SHA-256 |
| --- | ---: | --- |
| Flow | 450,872 | `5cdc30a7db41ecfcb70e32a7b1508b328337073ac1826de51a8115823c7b4f16` |
| Flow Visuals | 139,343 | `372d0b6c60b42f7b5569f755ed7962b098be08b00f0571c36e68585370455d7d` |

The two native archives are unsigned and have the same mod ID. Install only one in an instance. This candidate is still being tested. Use the [alpha.50 release](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.50) for the published download.

## Standalone installation

The launcher built [one client and a dedicated server](install.json) from a fresh extraction of `Flow.hmod` in separate directories. The prebuilt Horizon game was reused. The launcher reported 70 seconds for the client and 88 seconds for the server. Both records listed only Flow `0.2.0-alpha.52` with installed source SHA-256 `5102179751ac4f3fd06b4eff0118f84fd5af4a9411b4c95b92cc1e8aaafbbbbf`. Neither was a trial build and neither left out a mod. The source hash identifies the launcher input. Use the archive checksum above to check the file itself.

The gameplay tests use copies of the [published Cove](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/CascadeCove.zip), SHA-256 `823b1f4b1ef1d5f8a90d4d09480cfb1bcedaf720e39be144a4bfc0600748a196`. This keeps the terrain and the starting water the same as alpha.50.
