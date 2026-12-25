#!/usr/bin/env bash
set -euo pipefail

assets_arg=${1:-assets}
screen_arg=${2:-screen}

mkdir -p "$screen_arg"
assets=$(cd "$assets_arg" && pwd)
screen=$(cd "$screen_arg" && pwd)

cd "$(dirname "${BASH_SOURCE[0]}")/../.."

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
test -n "$version"

dmg=$(find "$assets" -maxdepth 1 -name 'tiller-*-macos.dmg' | head -1)
test -n "$dmg"

work=$(mktemp -d)
mount=$work/mount
install_dir=$HOME/Applications
app=$install_dir/tiller.app
settings_dir="$HOME/Library/Application Support/tiller"
settings_file="$settings_dir/desktop.toml"
pid=

cleanup() {
    if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
        kill "$pid" 2>/dev/null || true
    fi
    if mount | grep -Fq " on $mount "; then
        hdiutil detach "$mount" -force >/dev/null 2>&1 || true
    fi
    rm -rf "$work"
}
trap cleanup EXIT

mkdir -p "$mount" "$install_dir" "$settings_dir"
if [ ! -f "$settings_file" ]; then
    printf 'version = 1\n' >"$settings_file"
fi

hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$dmg"

test -d "$mount/tiller.app"
test -L "$mount/Applications"
plutil -lint "$mount/tiller.app/Contents/Info.plist"
codesign --verify --deep --strict "$mount/tiller.app"

arches=$(lipo -info "$mount/tiller.app/Contents/MacOS/tiller")
printf '%s\n' "$arches" | grep -q 'arm64'
printf '%s\n' "$arches" | grep -q 'x86_64'

rm -rf "$app"
ditto "$mount/tiller.app" "$app"
hdiutil detach "$mount"

printed=$("$app/Contents/MacOS/tiller" --version)
test "$printed" = "tiller $version"

"$app/Contents/MacOS/tiller" >"$work/stdout.log" 2>"$work/stderr.log" &
pid=$!

has_window() {
    swift - "$1" <<'EOF'
import CoreGraphics
import Foundation

guard CommandLine.arguments.count == 2, let target = Int32(CommandLine.arguments[1]) else {
    exit(2)
}

let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
for entry in list {
    let owner = entry[kCGWindowOwnerPID as String] as? Int32 ?? -1
    let layer = entry[kCGWindowLayer as String] as? Int32 ?? -1
    if owner == target && layer == 0 {
        exit(0)
    }
}
exit(1)
EOF
}

found=0
for _ in $(seq 1 60); do
    if ! kill -0 "$pid" 2>/dev/null; then
        cat "$work/stderr.log" >&2 || true
        echo "tiller exited before opening a window" >&2
        exit 1
    fi
    if has_window "$pid"; then
        found=1
        break
    fi
    sleep 0.5
done

if [ "$found" -ne 1 ]; then
    cat "$work/stderr.log" >&2 || true
    system_profiler SPDisplaysDataType >&2 || true
    echo "no window appeared within 30 seconds" >&2
    exit 1
fi

settings_are_kept=
for _ in $(seq 1 40); do
    if [ "$(cat "$settings_file")" != 'version = 1' ]; then
        settings_are_kept=yes
        break
    fi
    sleep 0.25
done

sleep 1
screencapture -x "$screen/macos-screen.png" || true

if [ -z "$settings_are_kept" ]; then
    echo "tiller did not write its settings" >&2
    exit 1
fi

osascript -e 'tell application id "app.tiller.desktop" to quit' >/dev/null 2>&1 || true
for _ in $(seq 1 20); do
    if ! kill -0 "$pid" 2>/dev/null; then
        break
    fi
    sleep 0.25
done
if kill -0 "$pid" 2>/dev/null; then
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
fi
pid=

rm -rf "$app"
test ! -e "$app"
test -f "$settings_file"
