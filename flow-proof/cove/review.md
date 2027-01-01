# Cascade Cove release checks

[Candidate source](https://github.com/TheApple05/Flow/tree/2676f816eb5a21794f4272f43737579490c6f505/flow) · [Install and recover](../../FLOW-GUIDE.md) · [Tests on the official SDK](unit-2676f81.txt)

This review covers the public Flow package, its optional world, instructions and isolated test configuration. It assumes a trusted local operator. Native code runs with the user's permissions. Read the source before installing any add-on. Keep backups away from the active game directory.

| Controls | Result | Scope and evidence |
| --- | --- | --- |
| 01, 05, 14, 20, 21 | N/A | Flow has no web frontend, agent, AI inference or URL import service. |
| 02, 06, 07, 08, 09, 11, 15, 18, 24 | N/A | Flow has no account records, privilege enrollment, commerce, redemption, identity provider, password store or database. Horizon owns player identity and operator membership. |
| 03, B02 | PASS | [Server commands](../../flow/src/lib.rs) require operator level 2. The [visitor and operator test](recovery/two-players.json) checks that a guest can select Voxel locally and only an operator can stop the spring. See the [test procedure](../../tools/flow_cove_server.py). |
| 04, 13 | PASS | [Public tree rules](../../tools/check_public_tree.py), selected Git paths and [source comparisons](../../tools/flow_verify.py) cover the mod and evidence. No credentials or private launcher configuration belong in these assets. |
| 10, 22 | PASS | Source and local tests. [Region bounds](../../flow/src/region.rs), [save and snapshot readers](../../flow/src/shore/codec.rs) and [extension validation](../../flow/src/integrations.rs) check lengths, coordinates, counts and finite values. The SDK tests include malformed saved data. |
| 12 | PASS | [The showcase importer](../../tools/flow_cove_server.py) uses a fresh destination. The tested world is fixed by [its hash and ten entries](world.json). This check applies only to that world. |
| 16, B03 | UNVERIFIED | [Cargo](../../flow/Cargo.toml) declares the Horizon SDK. [The manifest](../../flow/horizon-mod.toml) pins Horizon and mixins. Runtime and transitive dependency advisory coverage needs a separate review before a stable release. |
| 17 | PASS | [Test setup](../../tools/flow_loopback.py) limits the isolated offline server to loopback, two test users and their allowlist. These settings are unsuitable for public hosting. |
| 19 | PASS | Source. The [interface](../../flow/src/api.rs) and [shore picture](../../flow/src/shore/codec.rs) carry water, climate and display information. They expose no account credentials. |
| 23, B01 | PASS | Source. [Extension access](../../flow/src/integrations.rs) requires an owner opt-in, a physical world mode and an available healthy shore. A busy or unavailable simulation declines writes. These checks govern the Flow API. A native mod still has operating system privileges. |
| 25 | PASS | Source. [Region size](../../flow/src/region.rs), source counts, surface and flight capacity, hull requests and phase interfaces are bounded. This establishes limits for Flow operations. Public server load and engine-level limits remain unmeasured. |
| B04 | UNVERIFIED | [Backup guidance](../../FLOW-GUIDE.md#automatic-physics-and-recovery) and [water reader](../../tools/flow_water_check.py). The [restored shelf](recovery/saved-water.json) reconciles saved water on the new build. Removing a mod leaves terrain edits intact. Test a rollback with a matched world and earlier package before relying on it. |
| B05 | UNVERIFIED | [Bundle recipe](../../tools/flow_bundle.py) and [download check](../../tools/flow_verify.py). Stop the game, preserve a copy for diagnosis and restore the old mod and its matching pre-upgrade world if a save fails. |
| AI01, AI02 | PASS | Source. The normal manifest contains the SDK dependency and no example dependency. The showcase is separate. Local fixture setup and test identities remain outside the mod. |
| AI03 | PASS | Operator permission checks and saved-state validation require live and local evidence, respectively. |
| AI04 | PASS | Scope. Development was limited to the authorized Flow repository and test instances. Only selected project files and redacted evidence enter the release. |

**Keep this build experimental.** The [offline preflight](recovery/preflight.json) compared 44 gameplay files and 169 files in the source ZIP against [419eed2](https://github.com/TheApple05/Flow/tree/419eed26e05dae0abf2fab6f873fa388302152e7). This local trial includes the tested gameplay files, optional builds and world. Documentation and evidence change before publication. Use the checksums on the release for actual downloads. Full downgrade, removal, public download and hardware coverage are separate checks. No coverage is claimed for third-party native code, external server configuration, unrelated engine subsystems or other hardware.
