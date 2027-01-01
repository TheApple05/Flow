# Flow API v1

[Contract](../flow/src/api.rs) · [Provider](../flow/src/integrations.rs) · [Build helper](../tools/flow_examples.py) · [Horizon services](../docs/modding/src/concepts/services.md) · [Horizon mod events](../docs/modding/src/concepts/mod-hooks.md)

The full Flow mod declares two server services and two typed events. None of the examples is required to run Flow. The client-only Visuals package has no server connection to these interfaces. An add-on needs the full version. Copy the contract exactly. Changes to unit conventions or wire layout require a new key. Horizon checks the side, service signature and event types at registration.

## Try an example

Start in the repository root. Use Python 3.11 or newer and the matching Horizon SDK. The output folder must be new. Run the build step separately inside each generated project that you want.

```sh
python tools/flow_examples.py examples-build
cd examples-build/lockkeeper
cargo horizon-mod build
```

The helper copies the shared Rust contract, pins the package and SDK to this Flow version, and declares the dependency on `flow` in each manifest. Install the resulting add-on with Flow using the same supported mod path. Both-side examples belong on the server and compatible clients. Tideglass belongs only on the client. Native code runs with the user's privileges. Review the code of every add-on you install.

| Contract | Example | Check |
| --- | --- | --- |
| 1 · Query | [Lockkeeper](lockkeeper/src/lib.rs) | Stand at the Cove shore. Compare `/lockkeeper gauge 0 63 8` with `/flow sample 0 63 8` at a similar step. The core command uses the same service. A dry column and an unavailable site are distinct. |
| 2 · Interaction | [Lockkeeper](lockkeeper/src/lib.rs) | Try `/lockkeeper pump 0 63 11 3 63 11 256` and `/lockkeeper ballast 0 63 11 65`. Both require the owner to enable `/flow extensions true`. The pump reports accepted units. The hull reports the submerged volume of one step at 65% occupancy in cubic blocks. Turn writes off again with `/flow extensions false`. |
| 3 · Presentation | [Tideglass](tideglass/src/lib.rs) | Changes fog, foam, clarity and reflections in a managed patch. Wade into the water and check the [optional depth-line shader](tideglass/assets/tideglass/shaders/pipeline/gauge.wgsl). Missing replacement pipelines fall back to Flow. No gameplay writes are needed. |
| 4 · Simulation | [Estuary](estuary/src/lib.rs) | With extensions enabled, its own surface-film model receives elapsed step and rain, and returns viscosity, density, contact area and shear for a drifting patch. Disable extensions to remove this coupling. The sample owns no permanent water storage. |

## Verify the four interfaces together

Use an empty folder of native projects containing the extracted gameplay package and the three generated examples. Select it in `horizon-launcher native-build` on a separate client instance. Tideglass is client-only, so leave it out of a dedicated server export.

Start a disposable copy of Cascade Cove and give the local operator access to Horizon's test controls. This test closes the water boundaries, moves water inside the pool and changes player mode and camera. It leaves extension writes off. Use a new world copy for the next trial.

```text
python tools/flow_addons.py --ctl PATH_TO_HORIZON_CTL --socket CONTROL_SOCKET --disposable --report addons.json --photo underwater.png
```

Compare `/estuary status` before and after the owner grants and revokes access. The step count tracks posted events. The proposal count measures the add-on's output. Some proposed cells can be dry or otherwise ineligible. Compare `/tideglass status` above and below the surface, then inspect the image. A rising counter proves that the handler received samples. Confirm shader selection separately in the image and renderer log.

## Server authority and units

- The read-only `CHEMISTRY` service uses `flow:composition_v1`. Sample a wet, loaded shore column with `composition(host, [x, y, z])`. The vertical coordinate must be inside the patch. The result represents the entire column at that tick. `celsius` is water temperature, distinct from climate. All remaining quantities except the tick are fractions in 0–1. Compare `/lockkeeper chemistry 0 63 11` and `/flow composition 0 63 11` on the same shore. Neither command requires extension writes.

- Use `WATER.get(host)` in a server handler. An absent or incompatible service yields `None`. Call `WATER.required(registrar)` at registration when the dependency is essential. Instances end with the server session. Reentrant or unavailable samples return `None`. Keep calls outside the simulation callback.
- Positions are Overworld block coordinates. Samples expose server tick, water surface Y, depth, pressure head in blocks of water, velocity in blocks per second, Horizon biome temperature when loaded, fresh fraction, sediment, aeration, rain, thunder and load state. Temperature is a local climate observation. A basin estimates velocity from open neighboring faces and labels ocean-fed regions as saline. The shoreline transports freshwater explicitly and samples its simulated velocity. Head is hydrostatic relative to the sampled block base.
- Gameplay calls are only available to installed server code. Flow provides no client-write packet. The operator's per-world switch grants all installed server add-ons access to a loaded, active, clean shoreline. It does not sandbox a native mod or replace the add-on's own checks for user commands. Lockkeeper requires operator level 2. Keep extensions off unless every server add-on is trusted.
- `transfer` moves up to 4,096 units per request. One unit is 1/4,096 of a cubic block. Two local endpoints debit the donor and carry its freshwater, sediment and foam to the receiving column. One absent endpoint is an external source of fresh water or a sink. Its accepted transfer goes into `edits`. A failed request returns zero. An invalid position cannot stand in for an absent endpoint.
- `stir` accepts a horizontal impulse of magnitude at most 4. `displace` accepts a hull box up to 24 blocks on each axis, its fractional occupancy and velocity. Submit it once per active tick. The return value is the submerged volume estimate in cubic blocks. An add-on owns its vessel dynamics and can use that displacement for buoyancy. Up to 16 hulls and 64 total service changes are accepted between steps.
- `PHASES` lets a simulation add-on contribute up to 128 interactions across all listeners per step. It owns its fluid state, properties, time integration and persistence. Return finite relative density (0.01–32), viscosity (0–64), coverage (0–1) and two shear components (−8 to 8). Invalid entries are ignored. This interface exchanges momentum with water. Future fluid modules can keep their own phase volume and rendering separate.
- `OPTICS` runs locally at a managed shoreline. Only the rendering controls affect Flow. A listener may use its own registered effects, particles and shader resources. The optional replacement receives the same geometry and packed inputs as [the reference shader](../flow/assets/flow/shaders/pipeline/shore.wgsl). The three low bits in each corner byte encode composition and velocity. The upper five hold aeration. Reflection and clarity use four bands. A replacement sees the draw kind in bits 8–10 of the first UV band. Keep auxiliary droplet, curtain and wet-surface geometry in mind when designing a material.

## What ran together

On [the first Cove prerelease](../flow-proof/cove/motion/README.md#extension-test), the Windows native client loaded Flow with all three example mods. Lockkeeper moved 256 units after operator opt-in. Estuary stopped receiving steps after revocation and Tideglass sampled the dive. The [closed pool](../flow-proof/cove/motion/addons.json) retained 13,102,824 units throughout the exercise. The [standalone gameplay trial](../flow-proof/cove/native/README.md) used Flow alone.

Repeat this test when changing the interface, package or Horizon runtime. Native and WebAssembly add-ons running together and remote clients on a dedicated server still need separate checks.
