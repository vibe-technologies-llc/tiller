#!/usr/bin/env bash
set -euo pipefail

folder=$(realpath "${1:?usage: run.sh EMPTY_FOLDER [TILLER_ARGUMENT]...}")
shift
repository=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
number=77
while [ -e "/tmp/.X11-unix/X$number" ]; do number=$((number + 1)); done
display=:$number
size=${DISPLAY_SIZE:-1280x820}

cargo build --quiet --manifest-path "$repository/Cargo.toml" -p tiller-desktop 2>"$folder/build.log"

mkdir -p "$folder/config" "$folder/state"
runtime=$(mktemp -d /tmp/tiller-desktop.XXXXXX)
export XDG_CONFIG_HOME=$folder/config XDG_STATE_HOME=$folder/state XDG_RUNTIME_DIR=$runtime
unset WAYLAND_DISPLAY DISPLAY

trap 'kill $(cat "$runtime/kwin.pid") $(jobs -p) 2>/dev/null; rm -rf "$runtime"' EXIT
trap 'exit 0' INT TERM

dbus-run-session -- sh -c 'echo $$ >"$XDG_RUNTIME_DIR/kwin.pid"; exec kwin_wayland "$@"' kwin --virtual --width "${size%x*}" --height "${size#*x}" \
    --socket isolated --no-lockscreen >"$folder/kwin.log" 2>&1 &
until [ -S "$XDG_RUNTIME_DIR/isolated" ]; do sleep 0.2; done

WAYLAND_DISPLAY=isolated Xwayland "$display" -noreset -geometry "$size" >"$folder/xwayland.log" 2>&1 &
until DISPLAY=$display xdotool getdisplaygeometry >/dev/null 2>&1; do sleep 0.2; done

DISPLAY=$display "$repository/target/debug/tiller" "$@" >"$folder/tiller.log" 2>&1 &
until DISPLAY=$display xdotool search --class '^tiller$' >/dev/null 2>&1; do sleep 0.2; done
echo "ready on DISPLAY=$display"
wait -n
