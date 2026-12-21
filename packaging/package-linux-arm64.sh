#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
version=$(python3 packaging/ci_version.py)
name="Bandwerk-$version-Linux-ARM64"
binary=target/release/bandwerk
test -x "$binary"
LC_ALL=C readelf -h "$binary" | grep -E 'Machine: +AArch64$'

mkdir -p dist
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir "$stage/$name"
install -m 755 "$binary" "$stage/$name/bandwerk"
install -m 644 LICENSE README.md assets/OFL-NotoSans.txt assets/LICENSE-GPUI-INPUT \
  assets/THIRD-PARTY-NOTICES.txt "$stage/$name/"
tar -czf "dist/$name.tar.gz" -C "$stage" "$name"
tar -xzf "dist/$name.tar.gz" -C "$stage" --one-top-level=check
test -x "$stage/check/$name/bandwerk"
cmp "$binary" "$stage/check/$name/bandwerk"
