#!/usr/bin/env python3
"""Check independently resolved workspace, fuzz and benchmark graphs for the shared contract families.

Run in an isolated export (outside workspace path overrides) through run-heavy.
Resolution preserves existing lock selections where constraints permit. Keep the
full metadata output and before/after locks in the caller-owned receipt folder.
"""
import argparse
import json
from pathlib import Path
import shutil
import subprocess

FAMILY = {"zencodec", "zencodec-testkit", "zencodec-io", "zencodec-media",
          "zencodec-media-testkit", "zencodec-coroutine", "zenmeta"}
PIXEL_FAMILY = {"zenpixels", "zenpixels-convert"}
REGISTRY_COHORT = {"zenjpeg", "garb", "linear-srgb", "how-far"}
FORKS = {
    "hayro-syntax": "git+https://github.com/lilith/hayro?",
    "tiff": "git+https://github.com/lilith/image-tiff?",
}
GRAPHS = [".", "zentiff/fuzz", "zenpdf/fuzz", "zensvg/fuzz", "zenjp2/fuzz", "zenexr/fuzz", "tools/exr-decode-bench"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipts", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    receipts = args.receipts.resolve()
    receipts.mkdir(parents=True, exist_ok=False)
    results = []
    fork_sources = {}
    for directory in GRAPHS:
        name = "workspace" if directory == "." else directory.replace("/", "-")
        out = receipts / name
        out.mkdir()
        lock = root / directory / "Cargo.lock"
        if lock.exists():
            shutil.copyfile(lock, out / "before.lock")
        command = ["cargo", "metadata", "--all-features", "--format-version", "1",
                   "--manifest-path", str(root / directory / "Cargo.toml")]
        with (out / "metadata.json").open("w") as stdout, (out / "resolution.log").open("w") as stderr:
            subprocess.run(command, cwd=root / directory, stdout=stdout, stderr=stderr,
                           check=True, timeout=600)
        shutil.copyfile(lock, out / "after.lock")
        packages = json.loads((out / "metadata.json").read_text())["packages"]
        shared = {}
        for package in packages:
            if package["name"] in FAMILY | PIXEL_FAMILY | REGISTRY_COHORT | FORKS.keys():
                shared.setdefault(package["name"], []).append({
                    "version": package["version"], "source": package["source"]})
        for crate, entries in shared.items():
            if crate in FORKS:
                source = entries[0]["source"] or ""
                query, _, resolved = source.partition("#")
                if len(resolved) != 40 or query != f"{FORKS[crate]}rev={resolved}":
                    raise RuntimeError(f"{directory}: expected a pinned fork for {crate}, got {source}")
                expected = fork_sources.setdefault(crate, source)
            else:
                expected = "registry+https://github.com/rust-lang/crates.io-index"
            if len(entries) != 1 or entries[0]["source"] != expected:
                raise RuntimeError(f"{directory}: expected {expected} for {crate}, got {entries}")
        results.append({"graph": directory, "shared": shared})
        (receipts / "graphs.json").write_text(json.dumps(results, indent=2) + "\n")
        print(f"{directory}: verified sources for {len(shared)} shared crate names", flush=True)


if __name__ == "__main__":
    main()
