# Flow roadmap

[Specification](Flow.md) · [Upstream](https://github.com/horizon-rust/horizon) · [Flow history](https://github.com/TheApple05/Flow/commits/flow)

| Stage | Status | Required proof |
| --- | --- | --- |
| 1. Finite water | [Basin and two clients passed](flow-proof/README.md) | Rerun with a published download and capture a matched baseline |
| 2. Living worlds | Regional prototype | Protected supplies, gate displacement, sea-level exchange and rain. Still need automatic ocean boundaries, groundwater, snowmelt, old saves and long-distance flow |
| 3. Gameplay and appearance | Partial | Three surface modes and initial impulses. Still need boat tilt, capsizing, extreme waves, TNT coupling, richer optics and unsupported-server tests |
| 4. Performance | Open throughout | Matched stock, disabled and enabled trials including separated clients and pressure under load |
| 5. Standalone distribution | Launcher-built client and server | Verified public download, clean client and dedicated server, restart, removal and rollback |
| Future | Deferred | Configurable erosion and damage, disabled by default |

## Baseline

- Initial upstream lookup `a9595eebd18cc9e775a53171b5ce681069810837`. Integration started at `73759eb175c3b6fb91acdf0f664287be52e1b7d7` after upstream advanced during setup.
- Runtime candidate [signed SDK 66610a2](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186) for 26.4.1. The fork continues to track main independently of the published SDK.
- [Scheduled fluid tick hook](https://github.com/horizon-rust/horizon/pull/31794) merged at `b3cc7b17f3270723d7ed90ae2e3c53a913c58c36`. [Fluid registry indexing](https://github.com/horizon-rust/horizon/pull/32019) merged at `50b99d440d77844658f4ce1c4294dda0b8fd6761`. [Model overrides](https://github.com/horizon-rust/horizon/pull/30715) merged at `c911b0ee7e699d0cacafbd58f68b683f4551eb6f`.
- Integrated `a37f5f3d8a87acb4f854ce895e72d15967beb567` at `9e7b5626ea60919f96d509c73f3c27ed9d9f9972`. The four upstream splits left Flow source and tests unchanged.
- [First playable implementation](https://github.com/TheApple05/Flow/commit/0abe783e4a) used zero fork-only engine changes. [Entity forces and weather controls](https://github.com/TheApple05/Flow/commit/227afa013d) compiled with the stock SDK. The surface is a local overlay, and simulation covers one explicitly selected volume. See [the test notes](flow-proof/README.md) for limits.

- Upstream client, mod and renderer file splits through `a7f300370f285a5aa0c2f00be90f52b9a212fb78` and `fbc79840a77ce5da368030e4471ab0f0b67fbfe0` integrated at `85b259c60634bf10eee9f6094fb3c6c4bbcad175`. No change in Flow source. [Try the packaged basin](FLOW-GUIDE.md).
