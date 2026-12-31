# Flow roadmap

[Specification](Flow.md) · [Upstream](https://github.com/horizon-rust/horizon) · [Flow history](https://github.com/TheApple05/Flow/commits/flow)

| Stage | Status | Required proof |
| --- | --- | --- |
| 1. Finite water | In development | Sealed gate, conserved equalization, protected waterfall, chunk reload, restart, two clients and native package |
| 2. Living worlds | Open | Oceans, groundwater, rain, snowmelt, waterfalls, old saves, pressure fountain, displacement and dam breach |
| 3. Gameplay and appearance | Open | Entity and boat forces, weather, TNT, controls, three visual styles, multiplayer and vanilla compatibility |
| 4. Performance | Open throughout | Matched stock, disabled and enabled trials including separated clients and pressure under load |
| 5. Standalone distribution | Open | Verified public download, clean client and dedicated server, restart, removal and rollback |
| Future | Deferred | Configurable erosion and damage, disabled by default |

## Baseline

- Initial upstream lookup `a9595eebd18cc9e775a53171b5ce681069810837`. Integration started at `73759eb175c3b6fb91acdf0f664287be52e1b7d7` after upstream advanced during setup.
- Runtime candidate [signed SDK 66610a2](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186) for 26.4.1. The fork continues to track main independently of the published SDK.
- [Scheduled fluid tick hook](https://github.com/horizon-rust/horizon/pull/31794) merged at `b3cc7b17f3270723d7ed90ae2e3c53a913c58c36`. [Fluid registry indexing](https://github.com/horizon-rust/horizon/pull/32019) merged at `50b99d440d77844658f4ce1c4294dda0b8fd6761`. [Model overrides](https://github.com/horizon-rust/horizon/pull/30715) merged at `c911b0ee7e699d0cacafbd58f68b683f4551eb6f`.
- No engine modifications required so far. Source inspection does not establish runtime compatibility. No playable release yet.
