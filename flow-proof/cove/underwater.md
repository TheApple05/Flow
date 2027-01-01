# Light below Cascade Cove

[Optics specification](../../Flow.md#23-clarity-and-transmission) · [Renderer](../../flow/src/shore/view.rs) · [Shader](../../flow/assets/flow/shaders/pipeline/lagoon.wgsl) · [Camera tool](../../tools/flow_take.py)

This experiment addresses two problems in the first test shots. Submerged gravel stayed evenly lit as waves passed overhead. Looking up, the underside of the water looked like a solid teal roof. The visual decision is pending a matched gameplay comparison.

## What should move

Watch the lower waterfall against the [Symplect3D gallery](https://github.com/tuzuminami/symplect3d). Water should stretch into strands and leave moving gaps over the rock. At a ledge, check the step in height, the transparency of a thin pool and the split into spray. On the beach, look for changing holes in the whitewater where the underlying sand is still visible.

The `develop/sea-spray` comparison uses the same authoritative solver as [2676f81](https://github.com/TheApple05/Flow/commit/2676f816eb5a21794f4272f43737579490c6f505). Elevated pools now share the ordinary surface optics and foam corners. A wet film is shaded separately from a breaking crest. The detailed renderer traces small cells in nearby foam using the two nearest bubble centres, and fades them out as they approach pixel size. The portable renderer uses moving noise bands. Both branches follow the local velocity for the sea. The elevated pool wire format currently supplies height, foam and composition without a flow vector.

Five programs, including the two water renderers, compiled to SPIR-V on the `66610a2` headers. The shader reads the engine's linearized RGB channels and raw alpha. All 256 possible byte values survived a single precision encode and decode check. That numeric check does not cover interpolation or driver differences. Capture the same underwater, shelf and waterfall views and measure frame cost before selecting this path.

Beneath a lit wave, watch the edges of a gravel block. Bright strands should sweep across the stone and break apart as the current changes. The stone texture should remain fixed. Shade, muddy water, foam, depth and sunset should weaken the highlights. A solid wall or a gap in the bed must never carry a floating patch.

Look up from the same spot. The sky should be easiest to see straight overhead. Near the edge of the view, the surface should reflect the rocks below the water. As the player rises through the same moving surface the circle of visible sky should give way to the open shore.

## How it works

The renderer estimates the block floor from the server's current surface and depth. It merges adjacent faces with the same lighting inputs into strips and rejects ambiguous depths. Only spare drawing capacity can be spent on these strips. At each pixel the opaque scene depth must agree with the projection. The shader uses the area change of a refracted bundle of rays under three overlapping waves to estimate the focus. Local current, suspended matter, light direction and terrain shadows influence this estimate. The underside reflection samples the local height and color field using a reflected ray.

The projection is an approximation. It covers horizontal faces in the upper eight blocks of the main shore. A narrow shelf, a vertical face and an unseen underside can be absent. Low and Potato skip this extra pass, as do the geometry view and third-party shader replacements. The model does not trace light through arbitrary geometry.

## Repeat the comparison

Use disposable copies of the same showcase save in separate sessions. Match the client, time, weather, world age, viewport and quality. Inspect the recorded server steps and water totals before attributing a change to the optics. Run in an isolated, untimed session. A screenshot of a bright patch alone cannot demonstrate motion.

```text
python tools/flow_take.py --ctl CTL --socket SOCKET --disposable --report bed-on.json --name bed-on --view gravel --style smooth --quality high --caustics on
python tools/flow_take.py --ctl CTL --socket SOCKET --disposable --report bed-off.json --name bed-off --view gravel --style smooth --quality high --caustics off
python tools/flow_take.py --ctl CTL --socket SOCKET --disposable --report up.json --name up --view window --style smooth --quality high
```

Repeat the first view at midnight, in rain and with a turbid plume. Use the same position above the waterline to check that the floor highlights stay on the floor. Measure frame cost separately with capture off.
