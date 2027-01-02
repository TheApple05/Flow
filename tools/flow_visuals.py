"""Prepare the client-only distribution from the same reviewed renderer."""
import argparse
from pathlib import Path


def client_files(files):
    """Map gameplay package paths and bytes to a render-only mod project."""
    text = files["src/lib.rs"].decode()
    hooks = text[text.index("    fn register("):text.index("    fn register_commands(")]
    # Only the full client has a height field for the camera.
    if "    fn camera_submersion(" in hooks:
        a = hooks.index("    fn camera_submersion(")
        b = hooks.index("    fn render_fog(", a)
        body = hooks[a:b].strip().splitlines()[1:]
        query = "        shore::view::submersion(e);"
        if body == [query, "    }"]:
            hooks = hooks[:a] + hooks[b:]
        elif body != [query, "        surface::immersion(e);", "    }"]:
            raise ValueError("unrecognized shore camera dispatch")
        # The client-only build observes stock submersion after stripping
        # the gameplay height correction with the other shore calls below.
    if "if !shore::view::fog(e)" in hooks:
        # Visuals uses ordinary Horizon water at the camera. Retain just
        # that branch, including when generating from a CRLF checkout.
        newline = "\r\n" if "\r\n" in hooks else "\n"
        delegated = newline.join((
            "        if !shore::view::fog(e) {",
            "            surface::fog(e);",
            "        }",
        ))
        if hooks.count(delegated) != 1:
            raise ValueError("unrecognized gameplay fog dispatch")
        hooks = hooks.replace(delegated, "        surface::fog(e);")
    # Visuals never registers the gameplay mod's network protocol.
    hooks = hooks.replace(" || shore::hulls::inspect(h, e)", "")
    hooks = hooks.replace(" || shore::route::inspect(h, e)", "")
    hooks = "".join(
        line for line in hooks.splitlines(keepends=True)
        if "shore::" not in line and "integrations::" not in line
    )
    if "ServerHost" in hooks or "LevelHost" in hooks or "HostSide" in hooks:
        raise ValueError("server hooks in client module")
    code = """//! Flow Visuals has no gameplay hooks. Install separately from Flow.
use mod_api::*;
mod surface;
mod terrain;
// The presentation-only build has no server exchanges.
#[allow(dead_code)]
mod dial;
mod menu;
mod profile;
const SHORE_RECEIVER: bool = false;
mod soundscape;

#[derive(Default)]
struct Visuals;

#[mod_api::horizon_mod]
impl Hooks for Visuals {
""" + hooks + "}\n"
    manifest = files["horizon-mod.toml"].decode()
    manifest = manifest.replace('name = "Flow"', 'name = "Flow Visuals"')
    manifest = manifest.replace('side = "both"', 'side = "client"')
    manifest = manifest.replace('Continuous surf, waterfalls, finite water and protected springs for Horizon',
                                'Client-only water surface effects for servers without Flow')
    # Retain the same id and shader namespace. Installing both would
    # otherwise register the same commands and render every surface twice.
    if 'side = "client"' not in manifest:
        raise ValueError("unexpected mod manifest")
    return {
        "horizon-mod.toml": manifest.encode(),
        "Cargo.toml": files["Cargo.toml"],
        "src/lib.rs": code.encode(),
        "src/terrain.rs": files["src/terrain.rs"],
        "src/dial.rs": files["src/dial.rs"],
        # Only the inland and lens phases run without the shore mesh.
        "src/profile.rs": files["src/profile.rs"].replace(
            b"pub(crate) enum Phase", b"#[allow(dead_code)]\npub(crate) enum Phase").replace(
            b"pub(crate) fn held(", b"#[allow(dead_code)]\npub(crate) fn held("),
        "src/surface/inland.rs": files["src/surface/inland.rs"],
        **{
            p: files[p]
            for p in ("src/surface/controls.rs", "src/surface/lake.rs", "src/surface/motion.rs", "src/surface/drift.rs",
                      "src/surface/lens.rs", "src/surface/visibility.rs",
                      "src/terrain/material.rs", "src/terrain/falls.rs")
            if p in files
        },
        "src/soundscape.rs": files["src/soundscape.rs"].replace(
            b"pub fn shore(", b"#[allow(dead_code)]\npub fn shore("),
        "src/menu.rs": files["src/menu.rs"].replace(b"pub fn panel_reply(", b"#[allow(dead_code)]\npub fn panel_reply(")
            .replace(b"pub fn field(", b"#[allow(dead_code)]\npub fn field(")
            .replace(b"pub fn record_server(", b"#[allow(dead_code)]\npub fn record_server(")
            .replace(b"pub fn leave_shore(", b"#[allow(dead_code)]\npub fn leave_shore(")
            .replace(b"pub fn observe(", b"#[allow(dead_code)]\npub fn observe(")
            .replace(b"pub fn replay(", b"#[allow(dead_code)]\npub fn replay("),
        "src/surface.rs": files["src/surface.rs"].replace(
            b"pub(crate) struct WaterEffects", b"#[allow(dead_code)]\npub(crate) struct WaterEffects").replace(
            b"pub(crate) fn water_effects(", b"#[allow(dead_code)]\npub(crate) fn water_effects(").replace(
            b"pub fn live_quality(", b"#[allow(dead_code)]\npub fn live_quality(").replace(
            b"pub fn incoming(", b"#[allow(dead_code)]\npub fn incoming(").replace(
            b"pub fn incoming_spills(", b"#[allow(dead_code)]\npub fn incoming_spills(").replace(
            b"pub fn shoreline(", b"#[allow(dead_code)]\npub fn shoreline(").replace(
            b"crate::shore::view::status()", b'"visuals only"').replace(
            b"crate::shore::view::waterline(host, e, handle, self.sun, silt)", b"0"),
        **{k: v for k, v in files.items() if k.startswith("assets/")},
    }


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path, help="new directory for cargo horizon-mod build")
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1] / "flow"
    paths = [root / "Cargo.toml", root / "horizon-mod.toml", root / "src/lib.rs",
             root / "src/surface.rs", root / "src/surface/inland.rs", root / "src/surface/controls.rs",
             root / "src/surface/lake.rs", root / "src/surface/motion.rs", root / "src/surface/drift.rs",
             root / "src/surface/lens.rs", root / "src/surface/visibility.rs",
             root / "src/terrain.rs", root / "src/terrain/material.rs", root / "src/terrain/falls.rs",
             root / "src/dial.rs", root / "src/menu.rs", root / "src/soundscape.rs", root / "src/profile.rs",
             *(root / "assets").rglob("*")]
    files = client_files({f.relative_to(root).as_posix(): f.read_bytes() for f in paths if f.is_file()})
    args.out.mkdir()
    for name, data in files.items():
        path = args.out / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)


if __name__ == "__main__":
    main()
