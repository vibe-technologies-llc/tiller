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
skill=$(realpath "$(dirname "$0")")
runtime=$(mktemp -d /tmp/tiller-desktop.XXXXXX)
export XDG_CONFIG_HOME=$folder/config XDG_STATE_HOME=$folder/state XDG_CACHE_HOME=$folder/cache XDG_RUNTIME_DIR=$runtime
export DBUS_SESSION_BUS_ADDRESS=unix:path=$runtime/bus
unset WAYLAND_DISPLAY DISPLAY

trap 'kill $(jobs -p) 2>/dev/null; rm -rf "$runtime"' EXIT
trap 'exit 0' INT TERM

dbus-daemon --config-file="$skill/bus.conf" --address="$DBUS_SESSION_BUS_ADDRESS" --nofork --nopidfile \
    >"$folder/bus.log" 2>&1 &
until [ -S "$runtime/bus" ]; do sleep 0.1; done
echo "$DBUS_SESSION_BUS_ADDRESS" >"$folder/bus.address"

if [ -n "${SECRETS:-}" ]; then
    echo "$SECRETS" >"$folder/secrets.mood"
    python3 "$skill/secrets.py" "$folder" >"$folder/secrets.log" 2>&1 &
    until busctl --address="$DBUS_SESSION_BUS_ADDRESS" status org.freedesktop.secrets >/dev/null 2>&1; do sleep 0.1; done
fi

if [ -n "${TRAY:-}" ]; then
    python3 "$skill/tray.py" "$folder" >"$folder/tray.log" 2>&1 &
    echo "$!" >"$folder/tray.pid"
    until busctl --address="$DBUS_SESSION_BUS_ADDRESS" status org.freedesktop.Notifications >/dev/null 2>&1; do sleep 0.1; done
fi

kwin_wayland --virtual --width "${size%x*}" --height "${size#*x}" \
    --socket isolated --no-lockscreen >"$folder/kwin.log" 2>&1 &
until [ -S "$XDG_RUNTIME_DIR/isolated" ]; do sleep 0.2; done

WAYLAND_DISPLAY=isolated Xwayland "$display" -noreset -geometry "$size" >"$folder/xwayland.log" 2>&1 &
until DISPLAY=$display xdotool getdisplaygeometry >/dev/null 2>&1; do sleep 0.2; done

DISPLAY=$display "$repository/target/debug/tiller" "$@" >"$folder/tiller.log" 2>&1 &
until DISPLAY=$display xdotool search --class '^tiller$' >/dev/null 2>&1; do sleep 0.2; done
echo "ready on DISPLAY=$display"
wait -n
