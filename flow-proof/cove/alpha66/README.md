# Light on the lagoon floor · alpha.66

[Flow source](https://github.com/TheApple05/Flow/tree/6a952788d149fcb2be2f9acde5552dc4d50747ba/flow) · [Previous comparison](../alpha65/README.md#lagoon-comparison) · [Roadmap](../../../FLOW-ROADMAP.md) · [Host revisions](../upstream.md)

In the [reference pool](https://github.com/tuzuminami/symplect3d/blob/965b58fdc5f9a11b504c71fb19c48c7b47b3b346/docs/images/examples/clear-water.jpg) you can follow a line of light across the bottom while another part of the wave reflects the sky. In [alpha.65](../alpha65/lagoon-realistic-high.png) those two surfaces are difficult to distinguish. The shot lost about 71% of its short-scale contrast compared with [alpha.64](../alpha65/alpha64-lagoon-realistic-high.png).

## What changed

The [ordinary water shader](../../../flow/assets/flow/shaders/pipeline/inland.wgsl) keeps short waves moving across each other when there is wind and little current. Local exposure still controls the strength. The current comes from the slope of connected water cells. Mirror Lake keeps its separate reflection path. The spring, inlet and stored water use the existing solver.

The [reference implementation](https://github.com/tuzuminami/symplect3d/blob/965b58fdc5f9a11b504c71fb19c48c7b47b3b346/src/caustics.rs) traces light through water. Flow approximates the change in area of a small bundle of sunlight using the curvature of four waves. A smaller area brightens the bottom. A wider one darkens it. The shader estimates the receiving depth from the first opaque surface behind the water and the local survey. It then follows the light back toward the sun through an average water plane. The approximation ignores changes in the broad bend within that small bundle and cannot read an exact scene colour behind the surface. The optical work does not change server forces.

## How to judge it

Use the [same route](../../../tools/flow_coast_views.py) and the same [showcase](../world.json) as alpha.65. Run `--study --inland --lake-edit`. After the three lagoon styles the script switches caustics off and back on in Realistic High. It checks the setting, the submitted inland count and the held water state. Inspect the sand, rock faces, and apparent depth of the pool separately. Brightness alone cannot tell whether two layers move convincingly.

For a real-time view, [the export tool](../../../tools/flow_take.py) now accepts `--view lagoon` and `--view creek` as well as `--view lake`. Keep the same disposable session, size, time and weather when comparing revisions. Use `--caustics on` or `--caustics off` with a lit water style. It restores the preceding settings after the take.

The composed inland shader passed Naga validation and emitted 55,432 bytes of SPIR-V. The three export poses match [the mod's travel destinations](../../../flow/src/showcase.rs).

## Archive verification

[337 regular tests](tests.txt) passed with warnings treated as errors. The optional profiler is separate. The [archive check](packages.json) matched both source manifests to the Flow tree `f92cb82b4c5140710373d55079a950dbb6c276a2` and checked every entry for archive damage. The six exported layouts match alpha.65.

| Native package | Files compared with source | Bytes | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 85 | 498,189 | `94e0df83bcc29d034a4ac578c0fc63a67a60fe43692d663e2f75260111abe09e` |
| [Flow Visuals](visuals.json) | 24 | 169,084 | `7fe7745b953cd8b5888cb27ae9783628d5244187b7e0e946165e4eff743e69eb` |
