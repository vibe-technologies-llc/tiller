#!/usr/bin/env bash
set -euo pipefail

output_arg=${1:-assets}
mkdir -p "$output_arg"
output=$(cd "$output_arg" && pwd)

cd "$(dirname "${BASH_SOURCE[0]}")/../.."

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
test -n "$version"

cargo_home=${CARGO_HOME:-$HOME/.cargo}
std_sources=$(rustc --print sysroot)/lib/rustlib/src/rust
remap="--remap-path-prefix=$cargo_home=/cargo"$'\x1f'"--remap-path-prefix=$PWD=/tiller"$'\x1f'"--remap-path-prefix=$std_sources=/rust"
c_flags="-ffile-prefix-map=$cargo_home=/cargo -ffile-prefix-map=$PWD=/tiller"

export MACOSX_DEPLOYMENT_TARGET=12.0
export CFLAGS="${CFLAGS:-} $c_flags"
export CXXFLAGS="${CXXFLAGS:-} $c_flags"
export CARGO_ENCODED_RUSTFLAGS=$remap

targets=(aarch64-apple-darwin x86_64-apple-darwin)

for target in "${targets[@]}"; do
    cargo build --locked --release --package tiller-desktop --target "$target"
done

target_root=${CARGO_TARGET_DIR:-target}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

staging=$work/dmg
bundle=$staging/tiller.app

mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources/licences"

lipo -create \
    "$target_root/aarch64-apple-darwin/release/tiller" \
    "$target_root/x86_64-apple-darwin/release/tiller" \
    -output "$bundle/Contents/MacOS/tiller"
chmod 755 "$bundle/Contents/MacOS/tiller"

printf 'APPL????' >"$bundle/Contents/PkgInfo"
python3 packaging/macos/plist.py "$version" "$bundle/Contents/Info.plist"
python3 packaging/icon.py icns packaging/tiller.svg "$bundle/Contents/Resources/tiller.icns"

cp LICENSE "$bundle/Contents/Resources/licences/LICENSE"
for font_licence in assets/fonts/*-LICENSE.txt; do
    cp "$font_licence" "$bundle/Contents/Resources/licences/${font_licence##*/}"
done

codesign --force --deep --sign - "$bundle"
codesign --verify --deep --strict "$bundle"

ln -s /Applications "$staging/Applications"

dmg="$output/tiller-${version}-macos.dmg"
rm -f "$dmg"
megabytes=$(du -sm "$staging" | cut -f1)
hdiutil create -volname tiller -srcfolder "$staging" -size "$((megabytes * 5 / 4 + 32))m" -fs HFS+ -ov -format UDZO "$dmg"
test -f "$dmg"
