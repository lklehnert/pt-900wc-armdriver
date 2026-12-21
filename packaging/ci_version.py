"""Determine the release version once and stamp only the CI build checkouts."""

import argparse
from pathlib import Path
import re
import subprocess
import tomllib


VERSION = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")


def parse(version):
    match = VERSION.fullmatch(version)
    if not match:
        raise ValueError(f"Ungültige Paketversion: {version}")
    parts = tuple(map(int, match.groups()))
    if parts[0] > 255 or parts[1] > 255 or parts[2] > 65535:
        raise ValueError(f"Version {version} überschreitet die MSI-Grenzen.")
    return parts


def release_version(base):
    tags = subprocess.check_output(["git", "tag", "--list", "v*"], text=True).splitlines()
    versions = {parse(tag[1:]): tag for tag in tags if VERSION.fullmatch(tag[1:])}
    if not versions:
        return base

    # A retry must reuse the tag for this commit, even after newer releases.
    here = subprocess.check_output(["git", "tag", "--points-at", "HEAD"], text=True).splitlines()
    existing = [version for version, tag in versions.items() if tag in here]
    if existing:
        return max(existing)

    latest = max(versions)
    tag = versions[latest]
    if subprocess.run(["git", "merge-base", "--is-ancestor", f"refs/tags/{tag}", "HEAD"]).returncode:
        raise ValueError(f"Der Build enthält {tag} nicht. Keine neue Version für einen veralteten Commit.")
    major, minor, patch = latest
    return max(base, (major, minor, patch + 1))


def stamp(version):
    parse(version)
    # Update only Bandwerk, leaving dependencies with the same version intact.
    for path in (Path("Cargo.toml"), Path("Cargo.lock")):
        data, matches = re.subn(
            r'(?m)(^name = "bandwerk"\nversion = ")[^"]+"',
            rf'\g<1>{version}"',
            path.read_text(encoding="utf-8"),
        )
        if matches != 1:
            raise ValueError(f"Keine eindeutige Bandwerk-Version in {path}.")
        path.write_text(data, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--release", action="store_true")
    mode.add_argument("--stamp")
    args = parser.parse_args()
    if args.stamp is not None:
        stamp(args.stamp)
    else:
        manifest = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))
        base = parse(manifest["package"]["version"])
        version = ".".join(map(str, release_version(base) if args.release else base))
        parse(version)
        print(version)
