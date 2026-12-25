#!/usr/bin/env bash
set -euo pipefail

readonly FOLDER=${2:?usage: emulator.sh start|stop FOLDER [AVD]}
readonly AVD=${3:-tiller}
readonly PORT=${EMULATOR_PORT:-5580}
readonly DEVICE=emulator-$PORT
readonly PATIENCE=180

is_booted() {
    [ "$(timeout 5 adb -s "$DEVICE" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]
}

start() {
    mkdir -p "$FOLDER"
    setsid emulator -avd "$AVD" -port "$PORT" -gpu swangle_indirect -no-window -no-audio -no-boot-anim \
        -no-snapshot -no-metrics >"$FOLDER/emulator.log" 2>&1 </dev/null &
    echo $! >"$FOLDER/emulator.pid"

    for _ in $(seq $((PATIENCE / 2))); do
        sleep 2

        if is_booted; then
            echo "ready as $DEVICE"
            return
        fi

        if ! kill -0 "$(cat "$FOLDER/emulator.pid")" 2>/dev/null; then
            tail "$FOLDER/emulator.log" >&2
            exit 1
        fi
    done

    echo "not booted within $PATIENCE seconds" >&2
    exit 1
}

stop() {
    adb -s "$DEVICE" emu kill
}

case $1 in
start) start ;;
stop) stop ;;
esac
