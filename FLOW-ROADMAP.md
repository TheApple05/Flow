# Flow roadmap

[Specification](Flow.md) · [Upstream](https://github.com/horizon-rust/horizon) · [Flow history](https://github.com/TheApple05/Flow/commits/flow)

| Stage | Status | Required proof |
| --- | --- | --- |
| 1. Finite water | [Basin and two clients passed](flow-proof/README.md) | Published alpha 1 repeated the gate with a stock and disabled [comparison](flow-proof/performance.md). [Both operators, unload and restart](flow-proof/dedicated.md) passed on alpha 2 |
| 2. Living worlds | [Regional and automatic tests](flow-proof/dam/README.md) | Spring diversion, fixed ocean, canal isolation, pressure fountain, saved dam, rain and cross-chunk drop passed. [Real ocean, ice, groundwater, survival buckets and held water](flow-proof/alpha3/README.md) passed. Need robust natural supplies, existing-world conversion and long-distance validation |
| 3. Gameplay and appearance | Partial | Boat crossed the dam. Three local styles rendered. [Client-only effects on a stock server](flow-proof/alpha3/README.md) passed. Need full roll and inversion, extreme waves, live hazard tests, stronger optics and motion comparisons |
| 4. Performance | [Uncapped regression](flow-proof/uncapped.md) | The average FPS target failed in both closed and opening tank tests. An empty mod lost over 20% too. Server load, hardware tiers and engine parity remain open. |
| 5. Standalone distribution | [Standalone prerelease](FLOW-GUIDE.md) | Client, dedicated server save, restart, disable, re-enable, removal and recovery tested on copies. [Two-client dedicated test](flow-proof/dedicated.md) passed on alpha 2. Cross-platform installs remain open |
| Future | Deferred | Configurable erosion and damage, disabled by default |

## Baseline

- Initial upstream lookup `a9595eebd18cc9e775a53171b5ce681069810837`. Integration started at `73759eb175c3b6fb91acdf0f664287be52e1b7d7` after upstream advanced during setup.
- Runtime candidate [signed SDK 66610a2](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186) for 26.4.1. The fork continues to track main independently of the published SDK.
- [Scheduled fluid tick hook](https://github.com/horizon-rust/horizon/pull/31794) merged at `b3cc7b17f3270723d7ed90ae2e3c53a913c58c36`. [Fluid registry indexing](https://github.com/horizon-rust/horizon/pull/32019) merged at `50b99d440d77844658f4ce1c4294dda0b8fd6761`. [Model overrides](https://github.com/horizon-rust/horizon/pull/30715) merged at `c911b0ee7e699d0cacafbd58f68b683f4551eb6f`.
- Integrated `a37f5f3d8a87acb4f854ce895e72d15967beb567` at `9e7b5626ea60919f96d509c73f3c27ed9d9f9972`. The four upstream splits left Flow source and tests unchanged.
- [First playable implementation](https://github.com/TheApple05/Flow/commit/0abe783e4a) used zero fork-only engine changes. [Entity forces and weather controls](https://github.com/TheApple05/Flow/commit/227afa013d) compiled with the stock SDK. The surface is a local overlay, and simulation covers one explicitly selected volume. See [the test notes](flow-proof/README.md) for limits.

- Upstream client, mod and renderer file splits through `a7f300370f285a5aa0c2f00be90f52b9a212fb78` and `fbc79840a77ce5da368030e4471ab0f0b67fbfe0` integrated at `85b259c60634bf10eee9f6094fb3c6c4bbcad175`. No change in Flow source. [Try the packaged basin](FLOW-GUIDE.md).

- [Alpha 1](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.1) released from `cf556b9ff2ed42b481572b85679b86ca3380475a`. [Download verification and comparison](https://github.com/TheApple05/Flow/commit/59f49d00d2efd1d1a2d39591760ceaba18500904).
- [Alpha 2 source](https://github.com/TheApple05/Flow/commit/e3a81583c1bd2398f765edf2eb75d9109b130bc6) added event-driven catchments, four-phase sleep, server-owned hydrology reserves, hull motion and pressure fronts. The shader uses local surface samples and a damped wave field. The native test executable passed 40 tests. The launcher built standalone client and dedicated exports. [Gameplay results](flow-proof/dam/README.md).
- Integrated `44dece07deaeb5ab3f42e49e5b14a8defc1c5c03` at `05913b942b768dec0333ae7a4cab0dbeb569aa53` and `9110e00f5250bd0bbf66026dd92e354e7c4b0091` at `0c4b9c28ae90a3667a744079646d9fd4b28bd534`. Motion and rendering files were split. The new internal motion paths are outside the public API used by Flow. Mod source was unchanged. Runtime evidence uses the signed nightly above.
- Separate high-end, integrated GPU, other OS and server performance qualification remains open. Capped averages do not establish parity. Latency and crowded multiplayer still require testing. Existing automation may sleep indefinitely at a missing chunk or saturated queue until a new event or explicit wake.

- [Alpha 2](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.2) released from `bdc937fb9f1c56653301c9f7257956afba901e05`. [Verified download](https://github.com/TheApple05/Flow/commit/9b6d364d3f) reproduced the dam. [Five rotated comparisons](flow-proof/uncapped.md) measured a significant regression against stock.
- Upstream `3309515b326f3555935ee5ada38884486d02abf1` and `b55a7229915369cf5f72fa45b8edf10171eeaf15` integrated at `e64c6fdb5a0be26882e7b403f5f2b5dd9163f902`. Item, internal API generator, travel and command source splits left the public SDK pin and all mod files unchanged.

- [Alpha 3 gameplay source](https://github.com/TheApple05/Flow/commit/403312a2796c0264bc304366f0e7691b93bff6d0) passed 52 automated tests. [Gameplay evidence](flow-proof/alpha3/README.md) covers survival buckets, freezing, recharge, the natural sea, moving a boat, restarting a sealed canal, server export and visual-only support on a stock server. The release retains the signed SDK pin above. The mod packages themselves are unsigned. Source integration through upstream `b55a7229915369cf5f72fa45b8edf10171eeaf15` is separate from the runtime pin.
- The earlier [renderer benchmark](flow-proof/uncapped.md) used `9ffbf73da5a8fd80e6f331f3a1ffd60838d2b879`. The subsequent change gives active automatic flows priority for four of every five updates. The measured scenes used a selected region with automatic simulation off. The queue is bounded and heavy world activity can still delay updates. No performance parity has been established.
