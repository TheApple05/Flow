# Reflections beyond the dock

[Roadmap](../../../FLOW-ROADMAP.md) · [Prior captures](../alpha61/README.md) · [Candidate source](https://github.com/TheApple05/Flow/commit/58852563167d163e00d9ae2453b7f1f2028f9093) · [Current public download](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.60)

The [high setting at Mirror Lake](../alpha61/lake-realistic-high.png) put the far bank outside the 16-block surface. The large blue area showed the bed, with very little reflection from the cliffs or trees.

## What changes

- The nearby surface still carries motion and contacts. A sufficiently large, deep and level body of inland water can also use the client’s loaded terrain. Only a matching exposed source can draw the distant sheet. This adds no water and requests no chunks from the server.
- The [client journal](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-mod-vocab/src/host/client_view.rs#L348-L359) reports changed, loaded and unloaded chunks. The client samples at most one 16 × 16 chunk per tick in a nine by nine window. It can take several seconds for the far bank to appear. The shader skips a four by four square only if the whole square lies below the reflected ray.
- The shader approximates the bank from surface heights, map colours and canopy heights. It cannot recover the back of an overhang, moving entities or individual leaf shapes from those columns. Low and Potato keep the simpler path.
- The exposed water face uses the original 16 coverage choices with more rows between the light at the surface and the darker bed. Multiplication in the upper tint ramp now happens before narrowing to eight bits.
- The section and the live overlay use the same level for partial water blocks. Stale spill hints still have to pass the water, kind and open-side checks.

## What must be measured

The composed inland shader passed Naga validation at 41,040 bytes of SPIR-V. The test crate passed a metadata check against SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186`.

Compare the [same travel cameras](../alpha61/coast.json) and use a temporary red marker across the lake to distinguish a reflected object from tint or sky. Compare the [tank profile](../alpha61/visuals-guest-1-smooth.png) and [operator counts](../alpha61/dedicated.json) on the same installed Horizon revision. These checks and the performance measurements remain open.
