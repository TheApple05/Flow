"""Generate buildable v1 API examples against exactly the packaged Flow SDK."""

import argparse
import json
import tomllib
from pathlib import Path

EXAMPLES = {
    "lockkeeper": ("Lockkeeper", "both", "A gauge and metered pump for Flow"),
    "estuary": ("Estuary", "both", "A sample viscous film and wind model for Flow"),
    "tideglass": ("Tideglass", "client", "A diagnostic optical depth shader for Flow"),
}


def generate(root: Path, target: Path):
    flow = root / "flow"
    main = tomllib.loads((flow / "horizon-mod.toml").read_text(encoding="utf-8"))
    pin = main["native"]
    target.mkdir(parents=True)
    for key, (name, side, desc) in EXAMPLES.items():
        project = target / key
        src = root / "flow-examples" / key
        files = [
            file
            for file in src.rglob("*")
            if file.is_file() and file.suffix in (".rs", ".wgsl")
        ]
        if any(
            file.relative_to(src).parts[0] not in ("src", "assets") or file.is_symlink()
            for file in files
        ):
            raise ValueError("unexpected example source")
        for file in files:
            dest = project / file.relative_to(src)
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(file.read_bytes())
        (project / "src" / "api.rs").write_bytes((flow / "src" / "api.rs").read_bytes())
        crate = (flow / "Cargo.toml").read_text(encoding="utf-8")
        (project / "Cargo.toml").write_text(
            crate.replace('"mod-flow"', f'"mod-{key}"'), encoding="utf-8"
        )
        fields = {
            "id": key,
            "name": name,
            "description": desc,
            "version": main["version"],
            "authors": main["authors"],
            "api": main["api"],
            "side": side,
            "capabilities": main["capabilities"],
        }

        def rows(data):
            return "".join(f"{k} = {json.dumps(v)}\n" for k, v in data.items())

        requires = {"flow": "=" + main["version"]}
        manifest = (
            rows(fields)
            + "\n[dependencies]\n"
            + rows(requires)
            + "\n[native]\n"
            + rows(pin)
        )
        (project / "horizon-mod.toml").write_text(manifest, encoding="utf-8")
        print(project)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, help="new directory")
    generate(Path(__file__).resolve().parents[1], parser.parse_args().out)
