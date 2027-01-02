# Cascade Cove · alpha.61

[Package source](https://github.com/TheApple05/Flow/tree/2bd9088f39036a6ffc09283912e41f6f12a790a2/flow) · [Playable alpha.60](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.60) · [Film and comparison views](../alpha60/README.md#thirteen-seconds-at-cascade-cove) · [Roadmap](../../../FLOW-ROADMAP.md#next-playable-goal)

## What changes outside the surf

A wave can hide a flat edge. The [quiet tank](../alpha60/visuals-guest-1-smooth.png) exposes the whole water column. At the [village gate](../alpha60/gates-sluice-1-near.png) the crest, the descending water and the downstream flood must also meet. Symplect3D’s [clear shallows](https://github.com/tuzuminami/symplect3d/blob/main/docs/images/gallery/03-tropical.jpg) and [falling sheet](https://github.com/tuzuminami/symplect3d/blob/main/docs/images/gallery/11-waterfall.jpg) show the intended separation of the thin edge, deeper water and air.

- The [section material](../../../flow/src/terrain/material.rs) uses a single light rim at the free surface and darker tones at the foot of the column. A middle block shares the same color with the ends that touch it. The nearest bank shades the surface and bends its reflection.
- A [finite spill](../../../flow/src/terrain/falls.rs) starts at the same two sloping corners as the water block underneath. Current transfer, an open face and a loaded water block determine where that material can appear. The [gate test](../../../tools/flow_cove_run.py) also reads the two rows immediately downstream on each client. An exposed level alone cannot establish downward movement.
- The [waterfall](../../../flow/src/shore/view.rs) skips edge calculations only when both ends of a segment lie beyond the same camera plane, with room for the widest possible strand and spray. The [comparison](../../../flow/src/shore/frustum.rs) keeps a full copy of the geometry, filters its finished faces against the camera and compares the ordered results including texture coordinates and color. It covers four views, three styles and four interpolation fractions, with a break in the stream. This checks CPU geometry. Shading and speed need separate measurements.

## Revisions and checks

The [optimized suite](tests.txt) passed 329 tests on [5eae97d](https://github.com/TheApple05/Flow/commit/5eae97da27381415457efb703df5e443eba01457). It leaves the separate mesh profile out of the regular suite. Both composed shaders passed Naga validation, with 32,700 bytes of SPIR-V for inland water and 19,188 for the general surface.

The first source comparison caught a mismatch. Cargo had regenerated the package version as alpha.61 while the committed lockfile still listed alpha.60. [The correction](https://github.com/TheApple05/Flow/commit/2bd9088f39036a6ffc09283912e41f6f12a790a2) changes that one version. The source, shaders, build settings and tests are identical between the two revisions. All [archive members](packages.json) passed the comparison against the corrected commit. All six API layouts match [alpha.60](../alpha60/packages.json).

| Unsigned native archive | Bytes | Source members | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 483,773 | 84 | `819fa842a3e88454423c14bc9fa87ca2851ea1a5ae9393ae8413c2e064ca5a2e` |
| [Flow Visuals](visuals.json) | 154,324 | 23 | `c5d0285217d6d7358d666020b14ad7ce38a87b8abf5b27a14bbc336d77d2608b` |

Flow tree `3f3dc17c60d9899fdd3ac390182fccaec8f0a6cd` · SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186` · [Horizon revisions](../upstream.md)

The unmodified Windows launcher 0.2.178 built the [gameplay client and dedicated server](install.json) from the checked archive on Horizon 26.4.1 nightly `0632bb989214233e82dcd837950a521c15d97d02`. Both selected only Flow and reported installed source `0978a8a02076123928dde80637e396fcb560bf0cefd9113fb0866c56aa635d05`. The launcher reported 73 seconds for the client and 79 for the server with the prebuilt game and optimized native libraries. [Binary hashes](libraries.json) · [Separate client-only installation](standalone-visuals.json)

## Exposed sides on an unmodified host

The [stock host and Visuals guest](client-only.json) agreed on all 800 eighths through Smooth, Realistic, Voxel, Off and back to Smooth. [Opening the gate](visuals-open.png) gave both players 128 wet cells, 25 downstream. The underlying water matched alpha.60.

| [Alpha.60](../alpha60/visuals-guest-1-smooth.png) | [Alpha.61](visuals-guest-1-smooth.png) |
| --- | --- |
| ![Previous tank](../alpha60/visuals-guest-1-smooth.png) | ![Visible color steps on the open face](visuals-guest-1-smooth.png) |

**Visual failure.** The side has a bright lip and a dark base, but the face has horizontal stripes. The median RGB of columns 186–225 in the original 960 × 540 Smooth capture changes from (167, 208, 231) at row 266 to (82, 151, 189) at 307. Distinct steps start at rows 271, 280, 289, 298 and 307. The 16 × 16 texture maps only six rows to that part of the column. The host already lays out 1,323 layers at 64 × 64 and the guest 1,324 at the same size. Use the available rows in the existing sprite and compare those same pixels before accepting a revision.

## Travel and the coast

The [camera route](coast.json) used a 1,024 × 576 client at seven chunks. Each viewpoint held one packet through Smooth, Realistic, Voxel, geometry and the return to Smooth. The channel also switched wetness off. The returning draw counts matched the initial ones at all five places, and supply advanced another 28 steps after each hold. The [channel](channel-realistic.png) and [crest](crest-smooth.png) show the existing waterfall and waves. These checks cover counts and water balance. Pixels can still change as time passes.

The [same route](https://github.com/TheApple05/Flow/blob/aa4fb60359de6248086f4079c505b7d3ea0b3c9a/tools/flow_coast_views.py) visited three inland sites and returned to the Cove with zero balance error at step 1,085. Disk state at 1,086 held 13,768,329 eighths, equal to 13,070,336 + 961,110 + 9,608,859 − 9,871,976.

| View | Radius on Auto / High | Inland quads on Auto / High | Observation |
| --- | --- | --- | --- |
| [Mirror Lake](lake-smooth-auto.png) | 12 / 16 | 358 / 539 | The centre of the view is about 31 horizontal blocks away. Even [Realistic High](lake-realistic-high.png) leaves much of the far water flat. The bed steps dominate the reflection. |
| [Creek](creek-smooth-auto.png) | 12 / 16 | 92 / 122 | The canopy frames a narrow run. Little motion reads on the surface in this still. |
| [Lagoon](lagoon-smooth-auto.png) | 12 / 16 | 508 / 686 | The underwater sand changes colour. Repeated bright lines are visible in the foreground. |

The advanced inland draw was active in all nine views. Increasing the quality setting alone did not solve the lake problem.

## Two operators at the dam

[Two clients and a dedicated server](dedicated.json) retained 4,488 eighths over two openings and two closings. The downstream counts matched at 165, 314, 783 and 879. The chest boat moved 7.8125 blocks downstream. After restart the dam remained live, the boat was present and the Cove reported zero balance error.

[Near operator](sluice-1-near.png) · [Opposite bank](sluice-1-far.png)

At the first opening both clients saw 3, 2, 5, 2 and 3 eighths along the sill at x = −98, y = 68, z = 16…20 with air on the outlet side. A visible part of the sheet is missing. The observations below occur during play. The camera reports are not simultaneous with the sill reads or each other.

| First opening | Recent hints | Still water blocks | Matched type | Exposed cells | Drawn faces |
| --- | ---: | ---: | ---: | ---: | ---: |
| Near | 16 | 13 | 13 | 12 | 5 |
| Opposite | 28 | 27 | 27 | 21 | 5 |

One survivor can emit several faces. Each exposed cell should contribute at least one. [The current path](https://github.com/TheApple05/Flow/blob/2bd9088f39036a6ffc09283912e41f6f12a790a2/flow/src/terrain/falls.rs#L280-L316) can still reject a partial cap after the water and open-side tests. Compare the known level of the water block directly with the height used by the section renderer. Preserve rejection of stale hints, dry cells and newly closed faces.

## CPU time at the same waterfall

The live Smooth waterfall took **41.65 µs of CPU time per frame**, down from 108.60 µs. The median combined time across the eleven Flow phases fell 22% in this view. In the held view it went up 1.5%. The largest live Smooth phase was then the sea, at 46.46 µs.

[Alpha.60 baseline](../alpha60/README.md#cpu-time-at-the-waterfall) · [Alpha.61 windows](cpu.json) · [Background activity](background.json) · [Ordered geometry comparison](geometry.json)

| Setting | Fall µs, .60 → .61 | All µs, .60 → .61 | All µs range, .61 | Fully interpolated frames per 1,200 |
| --- | ---: | ---: | ---: | ---: |
| Smooth, clear | 108.60 → 41.65 | 288.46 → 225.04 | 203.20–233.76 | 4 → 21 |
| Smooth, held | 105.55 → 107.27 | 352.94 → 358.18 | 352.77–381.61 | 1200 → 1200 |
| Smooth, rain | 111.29 → 47.13 | 303.39 → 238.23 | 236.17–251.65 | 5 → 4 |
| Geometry | 115.21 → 48.69 | 258.25 → 186.99 | 181.65–201.65 | 8 → 9 |
| Realistic | 119.39 → 52.40 | 316.18 → 262.87 | 240.40–285.53 | 6 → 20 |

The same Auto preset, 960 × 540 Vulkan view, RTX 3090 and two logical CPUs were used for both. Each row gives the median of five 240-frame window means. The combined column sums phases within each window before taking its median. These are two separate runs. Water steps and the mix of fully interpolated frames differ. The water budget closed before and after every group.

The separate geometry fixture replayed steps 225, 408 and 480. The original and culled versions emitted the same ordered quad counts and digests at all three steps. The alpha.61 test binary comes from 5eae97d and the installed client from the lockfile correction 2bd9088. These figures do not measure the lake shader, GPU work or FPS against an unmodified game.
