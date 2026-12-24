#!/usr/bin/env bash
set -euo pipefail

output=$(realpath -m "${1:-$PWD/deb-artifacts}")

cd "$(dirname "${BASH_SOURCE[0]}")/../.."

cargo_version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
test -n "$cargo_version"
version="${cargo_version//-/\~}-1"
architecture=$(dpkg --print-architecture)

packaging/build.sh

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
chmod 755 "$work"

shared_library_dependencies() {
    mkdir -p "$work/shlibs/debian"
    printf 'Source: tiller\n\nPackage: tiller\nArchitecture: any\n' >"$work/shlibs/debian/control"
    (cd "$work/shlibs" && dpkg-shlibdeps -O -e"$1") | sed -n 's/^shlibs:Depends=//p'
}

stage_part() {
    local part=$1 name=$2
    stage="$work/$name"
    packaging/install.sh "$part" "$stage" "/usr/share/doc/$name"
    mv "$stage/usr/share/doc/$name/LICENSE" "$stage/usr/share/doc/$name/copyright"
    mkdir -p "$stage/DEBIAN"
}

seal() {
    local name=$1 section=$2 depends=$3 recommends=$4 description=$5 long=$6
    {
        printf 'Package: %s\n' "$name"
        printf 'Version: %s\n' "$version"
        printf 'Architecture: %s\n' "$architecture"
        printf 'Maintainer: Tiller\n'
        printf 'Section: %s\n' "$section"
        printf 'Priority: optional\n'
        printf 'Installed-Size: %s\n' "$(du -sk --exclude=DEBIAN "$stage" | cut -f1)"
        printf 'Depends: %s\n' "$depends"
        if [ -n "$recommends" ]; then
            printf 'Recommends: %s\n' "$recommends"
        fi
        printf 'Description: %s\n' "$description"
        printf ' %s\n' "$long"
    } >"$stage/DEBIAN/control"
    dpkg-deb --root-owner-group --build "$stage" "$output/${name}_${version}_${architecture}.deb"
}

built=$(realpath "${CARGO_TARGET_DIR:-target}/release")

mkdir -p "$output"

stage_part server tiller-server
printf '/etc/tiller/tiller.toml\n' >"$stage/DEBIAN/conffiles"
for script in postinst prerm postrm; do
    install -m755 "packaging/debian/server.$script" "$stage/DEBIAN/$script"
done
seal tiller-server net "$(shared_library_dependencies "$built/tillerd")" 'polkitd, ffmpeg, git' \
    'Serves a Klipper printer to every tiller app' \
    'tillerd runs beside Klipper, speaks the Moonraker API and serves the website.'

stage_part desktop tiller
libraries=$(shared_library_dependencies "$built/tiller")
seal tiller utils "$libraries, libvulkan1, libegl1, libwayland-client0, libwayland-egl1" \
    'mesa-vulkan-drivers' \
    'Controls Klipper printers' \
    'The native desktop app for printers that speak the Moonraker API.'
