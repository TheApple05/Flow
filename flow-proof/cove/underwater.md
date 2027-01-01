# Light below Cascade Cove

[Optics specification](../../Flow.md#23-clarity-and-transmission) · [Renderer](../../flow/src/shore/view.rs) · [Shader](../../flow/assets/flow/shaders/pipeline/lagoon.wgsl) · [Camera tool](../../tools/flow_take.py)

This experiment addresses two problems in the first test shots. Submerged gravel stayed evenly lit as waves passed overhead. Looking up, the underside of the water looked like a solid teal roof. The visual decision is pending a matched gameplay comparison.

## What should move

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
