"""Check the working tree or rehearse a source release from local HEAD."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
LOCKED = ("--locked", "--offline")


def run(directory, *args, capture=False, **env):
    print("+", *args, flush=True)
    return subprocess.run(
        args, cwd=directory, check=True, env={**os.environ, **env},
        stdout=subprocess.PIPE if capture else None,
    ).stdout


def metadata(source):
    data = json.loads(run(source, "cargo", "metadata", "--format-version", "1", *LOCKED, capture=True))
    packages = data["packages"]
    def graph(edges):
        tree = run(source, "cargo", "tree", *LOCKED, "--edges", edges,
                   "--prefix", "none", "--format", "{p}", capture=True)
        return {line.split()[0] for line in tree.decode().splitlines()}

    # Cargo metadata may include unused target-specific packages.
    runtime = {"unison", "contour-math"}
    build = {"toml", "serde_core", "serde_spanned", "toml_datetime", "toml_parser", "winnow"}
    if graph("normal") != runtime or graph("normal,build") != runtime | build:
        raise SystemExit("Unexpected dependency graph. Review the library boundary.")
    if sum(p["name"] == "contour-math" for p in packages) != 1:
        raise SystemExit("Expected one shared contour-math revision.")
    root = next(p for p in packages if p["id"] == data["resolve"]["root"])
    math = next(p for p in packages if p["name"] == "contour-math")
    if root["publish"] != [] or root["license"] != "GPL-3.0-or-later":
        raise SystemExit("Review publication settings and licensing.")
    url, _, revision = (math["source"] or "").partition("#")
    # Require the full 40-digit Git object ID so Cargo resolves the exact pin.
    if len(revision) != 40 or url != f"git+https://github.com/tonewright/contour?rev={revision}":
        raise SystemExit("Expected contour-math pinned to its resolved Git revision.")
    print(f"Checking Unison {root['version']} with contour-math {revision}", flush=True)
    return root


def verify(source, args):
    package = metadata(source)
    run(source, "cargo", "fmt", "--check")
    run(source, "cargo", "build", *LOCKED)
    for profile in [(), ("--release",)]:
        run(source, "cargo", "test", *LOCKED, *profile, "--quiet")
    run(source, "cargo", "clippy", *LOCKED, "--all-targets", "--", "-D", "warnings")
    run(source, "cargo", "test", *LOCKED, "--all-features", "--quiet")
    run(source, "cargo", "clippy", *LOCKED, "--all-features", "--all-targets", "--", "-D", "warnings")
    run(source, "cargo", "doc", *LOCKED, "--all-features", "--no-deps", RUSTDOCFLAGS="-D warnings")
    for target in package["targets"]:
        if "example" in target["kind"]:
            run(source, "cargo", "run", *LOCKED, "--example", target["name"])
    if args.bench:
        run(source, "cargo", "bench", *LOCKED, "--benches")
    for exe in args.blender:
        run(source, "cargo", "test", *LOCKED, "--release", "--test", "blender",
            "--", "--ignored", "--nocapture", BLENDER=str(exe.resolve(strict=True)))


def consumer(source):
    """Compile the public example without inheriting Unison's dependencies."""
    client = source.parent / "consumer"
    client.mkdir()
    (client / "Cargo.toml").write_text(
        f'''[package]
name = "unison-smoke"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
unison = {{ path = "../{source.name}" }}
''', encoding="utf-8")
    (client / "src").mkdir()
    shutil.copyfile(source / "examples/contacts.rs", client / "src/main.rs")
    run(client, "cargo", "generate-lockfile", "--offline")
    run(client, "cargo", "run", *LOCKED, "--release")


def archive(args):
    commit = run(ROOT, "git", "rev-parse", "--verify", "HEAD", capture=True).decode().strip()
    if run(ROOT, "git", "status", "--porcelain", capture=True):
        print("Working tree changes are excluded. Testing commit", commit, flush=True)
    output = ROOT / "target/release-check"
    output.mkdir(parents=True, exist_ok=True)
    name = f"unison-{commit[:12]}"
    with tempfile.TemporaryDirectory(dir=output) as temp:
        candidate = Path(temp) / f"{name}.zip"
        run(ROOT, "git", "archive", "--format=zip", f"--prefix={name}/",
            "-o", str(candidate), commit)
        with ZipFile(candidate) as files:
            files.extractall(temp)
        source = Path(temp) / name
        verify(source, args)
        consumer(source)
        destination = output / candidate.name
        candidate.replace(destination)
        print("Verified source archive", destination)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", action="store_true", help="test and archive committed HEAD")
    parser.add_argument("--bench", action="store_true", help="run the synthetic benchmarks")
    parser.add_argument("--blender", type=Path, action="append", default=[], help="Blender executable, repeatable")
    options = parser.parse_args()
    if options.archive:
        archive(options)
    else:
        verify(ROOT, options)
