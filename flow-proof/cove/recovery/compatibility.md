# Cascade Cove package compatibility

[Game and two-player test](README.md) · [Package sizes and SHA-256](launcher.json) · [Install and recovery guide](../../../FLOW-GUIDE.md) · [Release checks](../review.md)

| Horizon 26.4.1 on Windows x86-64 | Native Flow | Native Visuals | WebAssembly Flow |
| --- | --- | --- | --- |
| [66610a2](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186) | Two clients and exported server | Launcher build | Integrated game and saved water |
| [b7fad5b](https://github.com/horizon-rust/horizon/releases/tag/sdk-b7fad5b4222906033b3a3621924169e9256b1eee) | API check only | API check only | Import check only |

The official launcher 0.2.178 listed both nightlies. We ran the Horizon SDK tool on each tested package and kept the exact [output](fits.txt). It compares the API items used by a native mod or the imports of the portable mod to each target. It cannot exercise the loader, shaders, server or game. These results describe the [first release candidate](https://github.com/TheApple05/Flow/tree/2676f816eb5a21794f4272f43737579490c6f505/flow). The corresponding upstream history includes [the source split](https://github.com/horizon-rust/horizon/pull/32304) in the newer SDK.

```powershell
cargo horizon-mod fits PATH_TO_PACKAGE --build 66610a21ef0f07dd79a9c333f58d96a10c3b4186 --build b7fad5b4222906033b3a3621924169e9256b1eee
```

Use each .hmod as the input. For Visuals, use a copy of the native package with its original .hmod extension. For Portable, use the .hmod inside the ZIP. Each installation needs only one of the three.
