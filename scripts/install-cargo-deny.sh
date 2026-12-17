#!/usr/bin/env bash
# Installs cargo-deny for CI from its release binary, checked against the
# SHA-256 written here, so no Docker image is built for it: the
# cargo-deny-action built one on every run, and that build failed now and
# then. Linux x86_64 only, as the CI jobs that use it.
#
#   scripts/install-cargo-deny.sh <dir>     puts cargo-deny in <dir>
#
# To update: set VERSION, download
# cargo-deny-<VERSION>-x86_64-unknown-linux-musl.tar.gz from the release,
# and set SHA256 to its digest after checking it against the release's
# .sha256 file.
set -euo pipefail

VERSION=0.22.3
SHA256=f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c

dir=${1:?usage: $0 <dir>}
name=cargo-deny-$VERSION-x86_64-unknown-linux-musl
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

curl --fail --silent --show-error --location --retry 5 --retry-delay 5 --retry-connrefused \
    --output "$tmp/$name.tar.gz" \
    "https://github.com/EmbarkStudios/cargo-deny/releases/download/$VERSION/$name.tar.gz"
echo "$SHA256  $tmp/$name.tar.gz" | sha256sum --check --quiet
tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
mkdir -p "$dir"
install -m 755 "$tmp/$name/cargo-deny" "$dir/cargo-deny"
echo "cargo-deny $VERSION installed in $dir"
