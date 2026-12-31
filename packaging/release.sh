#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -m) == x86_64 && $(uname -s) == Linux ]]
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-beta\.[0-9]+)?$ ]]
[[ ${GITHUB_REF_NAME:-v$version} == "v$version" ]]
out=$PWD/dist
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
unset LD_PRELOAD
export RUSTFLAGS="--remap-path-prefix=$HOME=/build -C target-cpu=x86-64"
cargo build --target-dir target/distribution --release --locked
dir="$work/cabc-rs-$version"
archive="cabc-rs-$version-linux-x86_64.tar.gz"
mkdir -p "$out" "$dir"/{systemd,integrations/gnome}
install -m755 target/distribution/release/cabc-rs install.sh uninstall.sh "$dir/"
install -m644 README*.md LICENSE config.example.toml BENCHMARKS.md CHANGELOG.md CONTRIBUTING.md SECURITY.md "$dir/"
install -m644 systemd/cabc-rs.service "$dir/systemd/"
install -m644 integrations/gnome/{extension.js,metadata.json} "$dir/integrations/gnome/"
tar --owner=0 --group=0 --numeric-owner -C "$work" -czf "$work/$archive" "cabc-rs-$version"
zip -q -j "$work/cabc-rs-gnome-$version.zip" "$dir/integrations/gnome/"*
sum=$(sha256sum "$work/$archive" | cut -d' ' -f1)
sed -e "s/@ARCH_VERSION@/${version/-beta./beta}/g" -e "s/@VERSION@/$version/g" \
    -e "s/@CHECKSUM@/$sum/g" packaging/PKGBUILD.in > "$work/PKGBUILD"
(
    cd "$work"
    export PKGEXT=.pkg.tar.zst PKGDEST="$work" PACKAGER='AngelosVC <124272941+AngelosVC@users.noreply.github.com>'
    makepkg --clean --noconfirm
    sha256sum "$archive" *.zip *.pkg.tar.zst > SHA256SUMS
    sha256sum -c SHA256SUMS
    cp "$archive" *.zip *.pkg.tar.zst SHA256SUMS "$out/"
)
