"""Build one API 1.24 package. Signing is delegated to the OpenIDEA CLI."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parent


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", default="openidea-plugin")
    parser.add_argument("--key", type=Path, help="Publisher key file outside the repository")
    args = parser.parse_args()
    config = tomllib.loads((ROOT / "plugin.toml").read_text("utf-8"))
    version = config["version"]
    if config["engines"]["openidea"] != "^1.24":
        raise ValueError("Expected plugin API 1.24")
    if config["contributes"].get("projectGenerators") != [{"path": "generators/vault.toml"}]:
        raise ValueError("Missing Document Vault project generator")
    if tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["package"]["version"] != version:
        raise ValueError("Plugin and Cargo versions differ")
    docs = [config["description-file"], config["change-notes-file"]]
    docs += [path[:-3] + ".zh-CN.md" for path in docs]
    catalog = json.loads((ROOT / "locales/zh-CN.json").read_text("utf-8"))
    labels = {config["name"], config["description"], *config["capabilities"]["reasons"].values()}
    for group in ("commands", "dialogs", "menus", "customEditors"):
        for item in config["contributes"][group]:
            labels.update(item[k] for k in ("title", "category", "submenu") if k in item)
    if not labels.issubset(catalog) or not all(isinstance(v, str) and v for v in catalog.values()):
        raise ValueError("Missing localized labels")
    for path in docs:
        if path.startswith("CHANGELOG"):
            heading = (ROOT / path).read_text("utf-8").splitlines()[2]
            if not heading.startswith(f"## {version} · "):
                raise ValueError(f"Unexpected version in {path}")

    sign = []
    if args.key:
        key = args.key.resolve(strict=True)
        if key.is_relative_to(ROOT):
            raise ValueError("Store the signing key outside the repository")
        sign = ["--key", str(key), "--publisher", "treedeep"]
    # Avoid embedding local checkout and Cargo registry paths in the published Wasm.
    flags = [f"--remap-path-prefix={base}={alias}" for base, alias in
             [(Path.home(), "/home/builder"), (ROOT, "/project")]]
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-wasip2"],
                   cwd=ROOT, env=env, check=True)
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    shutil.copyfile(ROOT / "target/wasm32-wasip2/release/treedeep_vault.wasm", dist / "plugin.wasm")
    name = f"{config['id']}-{version}" + ("" if sign else "-unsigned") + ".oiplugin"
    with tempfile.TemporaryDirectory(dir=dist) as tmp:
        package = Path(tmp) / name
        run(args.cli, "pack", ".", *sign, "--out", str(package))
        run(args.cli, "check", str(package))
        required = docs + ["plugin.toml", "password-settings.json", "dist/plugin.wasm", "web/locked.html", "web/password.html",
                           "locales/zh-CN.json", "generators/vault.toml", "icon.svg", "NOTICE.md"]
        with zipfile.ZipFile(package) as archive:
            if archive.testzip() or any(archive.read(path) != (ROOT / path).read_bytes() for path in required):
                raise ValueError("Package integrity check failed")
            if sign and json.loads(archive.read("SIGNATURE.json"))["publisher"] != "treedeep":
                raise ValueError("Unexpected publisher")
        output = dist / name
        package.replace(output)
    print(hashlib.sha256(output.read_bytes()).hexdigest(), name)


if __name__ == "__main__":
    main()
