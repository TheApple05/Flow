# Cascade Cove · alpha.58

[Source `21f5a8a640ca78f52e2170d42346a52246899590`](https://github.com/TheApple05/Flow/commit/21f5a8a640ca78f52e2170d42346a52246899590) · [Alpha.57](../alpha57/README.md) · [Roadmap](../../../FLOW-ROADMAP.md#next-playable-goal) · [Horizon revisions](../upstream.md)

## The player, the wave and the boat

A wave produced ten false strokes on [alpha.57](../alpha57/driver.json). The [recovery camera](../alpha57/rescue-seated.png) also showed a green sheet above a dry rail. The [separate continuation](../alpha57/rescue.json) measured about 0.737 blocks from the keel to the uncut gauge surface.

- The [server](../../../flow/src/craft.rs) checks the first controlling passenger against the [direction flags](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/network/remote/tick.rs#L354-L362) sent on [input changes](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/network/remote/player_state.rs#L106-L116). The [player input event](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/network/lan/mod.rs#L1131-L1141) updates transient state. Release and logout clear the entry. The wake still uses travel when the driver is coasting. A stroke also needs a held direction and consecutive accepted motion.
- [Blade contacts](../../../flow/src/shore/keel.rs) now remember the direction of the pull when the blade entered. The reflection spreads aft and sideways. The newest four contacts fit inside the same shader buffer. When the angle stops, the guest eases the blades toward the [stock rest pose](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/entities/boats/mod.rs#L2087-L2101).
- The visible surface approaches the timber over 0.6 blocks. The dry rail correction fades as water fills the hull or a breaking crest covers it. It leaves the volume ledger and the locally controlled rider in place.

## A narrower offshore crest

[Second-order Stokes waves, section 2](https://svn.oss.deltares.nl/repos/xbeach/Courses/DSD_2017/00_software/XBeach/literature/Daly_2009_Low%20Frequency%20Waves%20in%20the%20Shoaling%20and%20Nearshore%20Zone%20A%20Validation%20of%20XBeach.pdf#page=24) add a harmonic at twice the incident frequency. In [Flow’s offshore mesh](../../../flow/src/shore/offshore.rs), each travelling sine with phase `φ` and amplitude `a` receives the deep-water correction `0.5 k a² (2 sin² φ − 1)` where resolved. The extra term averages to zero over a full cycle before the existing height limits. It fades in shallow water and at coarse spacing, vanishes for non-propagating components and leaves the solved boundary intact. The same vertices determine the waterline and the visible surface. The server retains its original flux calculation.

[Dupuy and Bruneton](https://liris.cnrs.fr/Documents/Liris-5812.pdf) use horizontal compression to concentrate whitecaps. Flow has a height grid at this distance. Its [shader](../../../flow/assets/flow/shaders/pipeline/lagoon.wgsl) estimates a crest from elevation and converging slopes. The pale cap is an optical estimate. Only the local solver measures entrained air. At the edge of the survey, [the adjoining water](../../../flow/assets/flow/shaders/pipeline/inland.wgsl) reduces the sky reflected by unresolved facets and lets the fogged terrain show through beneath the surface.

## Build record

Flow tree `7e27c82f3322e11a0bc17dea92fe4880c5042186` · SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186` · Stock Horizon `0632bb989214233e82dcd837950a521c15d97d02`

The [initial source](https://github.com/TheApple05/Flow/commit/746d9af743be484068af3cf7cfd631b287ec255f) compiled both new shaders. The new rail test inferred a 64-bit offset for a 32-bit position. The pinned commit types that sample explicitly. Upstream [queue tooling](https://github.com/horizon-rust/horizon/commit/9bce52257f271ad3c297b1f00485dc645f0a70cc) changed during the check. It has no runtime effect.

[323 optimized tests passed](tests.txt) with one isolated profile skipped. These include no-input drift, blade direction, the dry rail, crest height and the mean over a whole wave.

| [Verified archives](packages.json) | Bytes | Source members checked | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 475,110 | 83 | `62a41a3a5c60b314d8225837e7ad5ecd860739b085e4e807068620c48f17ec48` |
| [Flow Visuals](visuals.json) | 148,918 | 23 | `ce1196d94c916e6a902486ed3a40e1b21601cd0c1436775991a1ce3fc45549b6` |

The six public API layouts match [alpha.57](../alpha57/packages.json). These are unsigned native mods. Use a disposable world.

The [unmodified Windows x64 launcher 0.2.178](install.json) compiled Flow on 26.4.1 nightly `0632bb989214233e82dcd837950a521c15d97d02`. The client took 69 seconds and the dedicated server 76 seconds on the prepared toolchain. Both contain only Flow. [Both native library hashes](libraries.json) matched disk, and both manifests identify the same installed source `406889618907c187cee453a9f6d576e5ee0e168514e0e55022a79ae752fbdbfc`.

Gameplay results will follow on the same source.
