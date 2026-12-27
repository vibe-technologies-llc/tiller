#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

packages=("$@")

if [ "${#packages[@]}" -eq 0 ]; then
    packages=(tiller-server tiller-desktop)
fi

case $(uname -m) in
    x86_64) target_cpu=x86-64 march=x86-64 ;;
    aarch64) target_cpu=generic march=armv8-a ;;
    *) echo "no baseline is set for $(uname -m)" >&2; exit 2 ;;
esac

cargo_home=${CARGO_HOME:-$HOME/.cargo}
std_sources=$(rustc --print sysroot)/lib/rustlib/src/rust
remap="--remap-path-prefix=$cargo_home=/cargo"$'\x1f'"--remap-path-prefix=$PWD=/tiller"$'\x1f'"--remap-path-prefix=$std_sources=/rust"

if [[ " ${packages[*]} " == *" tiller-server "* ]]; then
    rm -rf dist/web
    CARGO_ENCODED_RUSTFLAGS="$remap"$'\x1f'"--cfg"$'\x1f'"erase_components" cargo xtask web
    test -f dist/web/index.html
fi

c_flags="-march=$march -mtune=generic -ffile-prefix-map=$cargo_home=/cargo -ffile-prefix-map=$PWD=/tiller"
export CFLAGS="${CFLAGS:-} $c_flags"
export CXXFLAGS="${CXXFLAGS:-} $c_flags"
export CARGO_ENCODED_RUSTFLAGS="-Ctarget-cpu=$target_cpu"$'\x1f'"$remap"
cargo build --locked --release "${packages[@]/#/--package=}"
