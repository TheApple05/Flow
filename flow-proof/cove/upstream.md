# Horizon revisions for Cascade Cove

[Trials](README.md) · [Development roadmap](../../FLOW-ROADMAP.md)

Tests name the client and SDK used. Updating the source baseline does not update installed Horizon binaries. Flow uses the public mod interface on both sides. No private engine patch is part of the gameplay package.

| Checkpoint | Source and implications |
| --- | --- |
| Initial integration | [Horizon 33bb472](https://github.com/horizon-rust/horizon/commit/33bb472d36d08b6a460b86ec57278cc46434f216) merged in [4b905e7](https://github.com/TheApple05/Flow/commit/4b905e7f47c231e7d4f9db19f81fdd45c2824b92). [Boat width](https://github.com/horizon-rust/horizon/commit/e4130454b624cbcd10d1c398f74b97b2bf711081) affects contact sampling. [Shader startup](https://github.com/horizon-rust/horizon/commit/571753f76c783c6069f100131c04967597cc0189) and [server rejoin](https://github.com/horizon-rust/horizon/commit/2b6c91255aeafd8f8b4c391bb6b542c1a3fb27f3) are relevant to clean installs and multiplayer. |
| Second integration | [Horizon 900ba5e](https://github.com/horizon-rust/horizon/commit/900ba5e46b5b4a9613d617612d8496e4bc855df3) merged in [e122d76](https://github.com/TheApple05/Flow/commit/e122d76906f401c4aea87a37f059828acf813ef2). The [20 changes](https://github.com/horizon-rust/horizon/compare/33bb472d36d08b6a460b86ec57278cc46434f216...900ba5e46b5b4a9613d617612d8496e4bc855df3) leave Flow source, API vocabulary and mod build tooling intact. The merged tree matched the prospective clean merge. |
| Third integration | [Horizon 2d5f3e4](https://github.com/horizon-rust/horizon/commit/2d5f3e47ebf4301e0f207a72b874f1be057a654a) merged in [9a004a3](https://github.com/TheApple05/Flow/commit/9a004a3f67a65e8b4cdffa42154ff710b7e7b24f). The launcher now prefers the same level file as the game when listing worlds. The pristine showcase contains only the generated vanilla level record. [Loading screen progress](https://github.com/horizon-rust/horizon/commit/1366b005433edba63c34f6a32ca91b34cae3186b) leaves the mod API unchanged. |
| SDK and runtime | [66610a2](https://github.com/horizon-rust/horizon/commit/66610a21ef0f07dd79a9c333f58d96a10c3b4186) for the initial playable development tests. [b7fad5b](https://github.com/horizon-rust/horizon/commit/b7fad5b4222906033b3a3621924169e9256b1eee) for cross-build SDK compatibility. |

## Implications for verification

- [Parallel Wasm module reads](https://github.com/horizon-rust/horizon/commit/ef65de31c9f7f18dc08f4d67f84216026d86e45e) affect module loading. Check native and WebAssembly loading independently. Benchmark after warm-up.
- [Far terrain](https://github.com/horizon-rust/horizon/commit/2717a456931c6854ba0025d4113e19d96b747784) and [Intel hand depth](https://github.com/horizon-rust/horizon/commit/e47116da105c2ae608ca797c8ec2ce62ad50e7de) concern the horizon and first-person viewing. Preserve the submerged and distant passes. The RTX 3090 cannot test the Intel-specific path.
- [Boat interaction advancements](https://github.com/horizon-rust/horizon/commit/c2d471c150b579310698845e6446487149998ac8) do not expose a hull roll axis. Verify passenger behavior and inversion separately from steering and heave.
- [Native world export](https://github.com/horizon-rust/horizon/commit/f1ad23f68decb0fb94cc8c1eb8aca9e9848edc5c) removes player UUIDs from additional level records. Flow builds the shared world from its generator in a new directory with no player history.
- [Headless particles](https://github.com/horizon-rust/horizon/commit/197b4153610e46d52c1be38f9955a05514da200d), [server backups](https://github.com/horizon-rust/horizon/commit/4db6452ccb02e8af4d54c0ffc4f9bda7a9bd9321) and [shutdown](https://github.com/horizon-rust/horizon/commit/909921097e77c42f4ce826aada7b78cf84138573) warrant explicit multiplayer and restart checks. Client particles remain cosmetic. The server counts simulated airborne water independently.
