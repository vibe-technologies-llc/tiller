#!/usr/bin/env bash
set -euo pipefail

usage='usage: run.sh <image> <tiller-sim> [scenario...]'
image=${1:?$usage}
simulator=$(realpath "${2:?$usage}")
shift 2

scenarios=(
    there_and_back_twice
    an_image_that_is_not_there
    a_tillerd_that_does_not_start
    a_place_that_cannot_be_taken
    interrupted_halfway
    killed_halfway
    killed_on_the_way_back
    a_container_program_that_fails
    both_set_to_start
    during_a_print
    behind_a_sign_in
    what_the_image_does
    a_picture_of_its_own
    neither_cameras_nor_graphics_chips
    by_compose
)
[ "$#" -eq 0 ] || scenarios=("$@")

PRETENDERS=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
export PRETENDERS

switch=$PRETENDERS/../tiller-container.sh
name=${TILLER_TEST_NAME:-tiller-test}-$$
work=$(mktemp -d)
program=

for each in docker podman; do
    if command -v "$each" >/dev/null && "$each" image inspect "$image" >/dev/null 2>&1; then
        program=$each
        break
    fi
done

test -n "$program" || { echo "no container program has the image $image" >&2; exit 2; }

rootless=
[ "$program" != podman ] || [ "$(id -u)" -eq 0 ] || rootless=yes

mapfile -t cameras_of_this_computer < <(compgen -G '/dev/video*')

if [ "$program" != podman ] && [ "${#cameras_of_this_computer[@]}" -gt 0 ]; then
    echo "this computer has cameras, and only podman can keep them out of the test" >&2
    exit 2
fi

fail() {
    echo "FAILED: $*"
    exit 1
}

keep_podman_from() {
    local covered

    {
        echo '[containers]'
        [ -z "$rootless" ] || echo 'userns = "keep-id"'
        echo 'volumes = ['

        for covered in "$@"; do
            if [ -d "$covered" ]; then
                printf '  "%s:%s:ro",\n' "$STAGE/nothing" "$covered"
            else
                printf '  "/dev/null:%s",\n' "$covered"
            fi
        done

        echo ']'
    } >"$STAGE/containers.conf"

    export CONTAINERS_CONF_OVERRIDE=$STAGE/containers.conf
}

free_ports() {
    python3 - <<'END'
import socket

listeners = [socket.create_server(("0.0.0.0", 0)) for _ in range(2)]
print(*(listener.getsockname()[1] for listener in listeners))
END
}

start_klipper() {
    "$simulator" --socket "$TILLER_SOCKET" --gcodes "$data/gcodes" >"$STAGE/klipper.log" 2>&1 &
    klipper=$!

    for _ in $(seq 100); do
        [ -S "$TILLER_SOCKET" ] && return
        sleep 0.1
    done

    fail "the pretend Klipper did not start"
}

stop_klipper() {
    kill -INT "$klipper"
    wait "$klipper" || true
}

furnish() {
    STAGE=$work/$1
    data=$STAGE/home/printer_data
    export STAGE

    mkdir -p "$STAGE/enabled" "$STAGE/nothing" "$STAGE/home/klipper/klippy" "$data"/{comms,config,database,gcodes/parts,logs,systemd}
    : >"$STAGE/enabled/moonraker.service"
    : >"$STAGE/systemctl"
    : >"$STAGE/unexpected"

    printf '[printer]\nkinematics: cartesian\n' >"$data/config/printer.cfg"
    printf '[server]\nport: 7125\n' >"$data/config/moonraker.conf"
    head -c 20000 /dev/urandom >"$data/database/moonraker-sql.db"
    printf 'MOONRAKER_ARGS="-m moonraker"\n' >"$data/systemd/moonraker.env"
    printf 'started\n' >"$data/logs/klippy.log"

    {
        printf 'G28\n'
        for turn in $(seq 2000); do
            printf 'G1 X%s Y100 Z0.2 F6000\n' "$((turn % 2 * 100 + 10))"
        done
    } >"$data/gcodes/long.gcode"
    printf 'G28\nG1 X10 Y10 Z0.2 F3000\n' >"$data/gcodes/parts/short.gcode"
    touch -d '2024-05-06 07:08:09' "$data/gcodes/long.gcode" "$data/config/printer.cfg"

    read -r TILLER_PORT TILLER_TRIAL_PORT < <(free_ports)
    TILLER_SOCKET=$data/comms/klippy.sock
    TILLER_CONTAINER=$name-$1
    TILLER_IMAGE=$image
    TILLER_CONFIG=$STAGE/etc
    export TILLER_PORT TILLER_TRIAL_PORT TILLER_SOCKET TILLER_CONTAINER TILLER_IMAGE TILLER_CONFIG
    PATH=$PRETENDERS/bin:$PATH

    keep_podman_from "${cameras_of_this_computer[@]}"
    start_klipper
    systemctl start moonraker.service
    wait_until moonraker
    before=$(picture_of_the_data)
}

clear_away() {
    systemctl stop moonraker.service || true
    "$program" rm --force "$TILLER_CONTAINER" >/dev/null 2>&1 || true
    [ ! -s "$STAGE/squatter.pid" ] || kill "$(cat "$STAGE/squatter.pid")" || true
    stop_klipper || true
}

picture_of_the_data() {
    local ours=(
        "(" -path ./comms -o -path ./tiller.redb -o -path ./timelapse -o -path ./timelapse_frames -o -name .thumbs ")"
    )

    (
        cd "$data"
        find . "${ours[@]}" -prune -o -printf '%P %y %m %U:%G\n' | sort
        find . "${ours[@]}" -prune -o -type f -printf '%P %T@\n' | sort
        find . "${ours[@]}" -prune -o -type f -print0 | sort -z | xargs -0 sha256sum
    )
}

info_on() {
    curl --silent --noproxy '*' --max-time 5 "http://127.0.0.1:$1/server/info" || true
}

who_is_on() {
    local info
    info=$(info_on "$1")

    case $info in
        *'"klippy_connected":true'*'"moonraker_version":"tiller-'*) echo tillerd ;;
        *'"klippy_connected": true'*'"moonraker_version": "v0'*) echo moonraker ;;
        '') echo nobody ;;
        *) echo "somebody else: $info" ;;
    esac
}

wait_until() {
    local on=${2:-$TILLER_PORT}

    for _ in $(seq 200); do
        [ "$(who_is_on "$on")" = "$1" ] && return
        sleep 0.1
    done

    fail "$1 should be on port $on, but it is $(who_is_on "$on")"
}

switch() {
    sh "$switch" "$@" </dev/null
}

says() {
    grep -q "$1" <<<"$2"
}

has_a_container() {
    "$program" container inspect "$TILLER_CONTAINER" >/dev/null 2>&1
}

expect_beside() {
    [ "$(who_is_on "$TILLER_PORT")" = moonraker ] || fail "Moonraker is not on its port"
    [ "$(who_is_on "$TILLER_TRIAL_PORT")" = tillerd ] || fail "tillerd is not beside Moonraker"
}

expect_instead() {
    [ "$(who_is_on "$TILLER_PORT")" = tillerd ] || fail "tillerd is not in Moonraker's place"
    [ "$(who_is_on "$TILLER_TRIAL_PORT")" = nobody ] || fail "the trial port is still taken"
    [ ! -e "$STAGE/moonraker.pid" ] || fail "Moonraker still runs"
    [ ! -e "$STAGE/enabled/moonraker.service" ] || fail "Moonraker would come up as well"
}

expect_back() {
    [ "$(who_is_on "$TILLER_PORT")" = moonraker ] || fail "Moonraker is not back"
    [ "$(who_is_on "$TILLER_TRIAL_PORT")" = nobody ] || fail "tillerd is still there"
    [ -e "$STAGE/enabled/moonraker.service" ] || fail "Moonraker would not come up after a reboot"
    ! has_a_container || fail "the container is still there"

    [ "$(picture_of_the_data)" = "$before" ] ||
        fail "the data changed: $(diff <(echo "$before") <(picture_of_the_data))"
}

start_the_container_as_after_a_reboot() {
    local policy
    policy=$("$program" container inspect --format '{{.HostConfig.RestartPolicy.Name}}' "$TILLER_CONTAINER" 2>/dev/null) || return 0

    [ "$policy" != always ] || "$program" start "$TILLER_CONTAINER" >/dev/null 2>&1 || true
}

start_moonraker_as_after_a_reboot() {
    [ ! -e "$STAGE/enabled/moonraker.service" ] || systemctl start moonraker.service
}

reboot() {
    systemctl stop moonraker.service
    "$program" kill "$TILLER_CONTAINER" >/dev/null 2>&1 || true
    "$program" stop -t 0 "$TILLER_CONTAINER" >/dev/null 2>&1 || true

    if [ "${1:-}" = tillerd_first ]; then
        start_the_container_as_after_a_reboot
        wait_until tillerd
        start_moonraker_as_after_a_reboot
    else
        start_moonraker_as_after_a_reboot
        start_the_container_as_after_a_reboot
    fi
}

there_and_back_twice() {
    for _ in 1 2; do
        switch beside
        expect_beside
        says 'there already' "$(switch beside)" || fail "it was started twice"

        reboot
        wait_until tillerd "$TILLER_TRIAL_PORT"
        wait_until moonraker

        switch instead
        expect_instead
        says already "$(switch instead)" || fail "it was put in place twice"
        switch status

        reboot
        wait_until tillerd
        expect_instead

        switch back
        expect_back

        : >"$STAGE/systemctl"
        switch back
        expect_back
        ! grep -q '^\(re\)\?start moonraker' "$STAGE/systemctl" || fail "Moonraker was restarted for nothing"

        reboot
        wait_until moonraker
        expect_back
    done
}

an_image_that_is_not_there() {
    TILLER_IMAGE=$name-missing

    ! switch instead || fail "it went on without an image"
    expect_back
}

a_tillerd_that_does_not_start() {
    TILLER_IMAGE=$name-broken

    printf 'FROM %s\nENTRYPOINT ["/usr/bin/tillerd", "--no-such-option"]\n' "$image" |
        "$program" build --quiet --tag "$TILLER_IMAGE" - >/dev/null

    sed 's/^patience_with_tillerd=.*/patience_with_tillerd=5/' "$switch" >"$STAGE/impatient.sh"
    switch=$STAGE/impatient.sh

    : >"$STAGE/systemctl"
    ! switch instead || fail "it says that it worked"
    "$program" rmi --force "$TILLER_IMAGE" >/dev/null

    expect_back
    ! grep -q '^\(stop\|restart\) moonraker' "$STAGE/systemctl" || fail "Moonraker was touched"
}

a_place_that_cannot_be_taken() {
    sed 's/^patience_with_tillerd=.*/patience_with_tillerd=10/' "$switch" >"$STAGE/impatient.sh"
    switch=$STAGE/impatient.sh

    switch beside
    : >"$STAGE/somebody-takes-the-port"

    ! switch instead || fail "it says that it worked"
    expect_back
}

interrupted_halfway() {
    echo TERM >"$STAGE/cut-off-by"

    ! switch instead || fail "it says that it worked"
    expect_back

    switch instead
    expect_instead
    switch back
    expect_back
}

killed_halfway() {
    echo KILL >"$STAGE/cut-off-by"

    ! switch instead || fail "it was not killed"
    wait_until moonraker
    sleep 2
    expect_back

    switch instead
    expect_instead
    switch back
    expect_back
}

killed_on_the_way_back() {
    local going_back

    switch instead

    sh "$switch" back </dev/null &
    going_back=$!

    while has_a_container; do
        sleep 0.05
    done

    kill -KILL "$going_back" || true
    wait "$going_back" || true
    wait_until moonraker
    sleep 2
    expect_back
}

a_container_program_that_fails() {
    switch instead

    PATH=$PRETENDERS/broken:$PATH switch back
    [ "$(who_is_on "$TILLER_PORT")" = moonraker ] || fail "Moonraker is not back"

    has_a_container || fail "nothing is left to come up again, so this proves nothing"

    systemctl stop moonraker.service
    start_the_container_as_after_a_reboot
    sleep 2
    [ "$(who_is_on "$TILLER_PORT")" = nobody ] || fail "tillerd came up after it was sent away"
    systemctl start moonraker.service

    switch back
    expect_back
}

both_set_to_start() {
    switch instead
    : >"$STAGE/enabled/moonraker.service"

    reboot tillerd_first
    sleep 1
    [ "$(who_is_on "$TILLER_PORT")" = tillerd ] || fail "tillerd lost the port"
    [ -e "$STAGE/moonraker.pid" ] || fail "Moonraker does not run without its port, so this proves nothing"
    says halfway "$(switch status)" || fail "status does not tell"

    switch back
    expect_back
}

ask_klipper() {
    python3 - "$TILLER_SOCKET" "$1" <<'END'
import socket
import sys

with socket.socket(socket.AF_UNIX) as klipper:
    klipper.settimeout(5)
    klipper.connect(sys.argv[1])
    klipper.sendall(sys.argv[2].encode() + b"\x03")
    heard = b""

    while b"\x03" not in heard:
        heard += klipper.recv(65536)

print(heard.split(b"\x03")[0].decode())
END
}

how_far_the_print_is() {
    ask_klipper '{"id":1,"method":"objects/query","params":{"objects":{"virtual_sdcard":null,"print_stats":null}}}' |
        python3 -c '
import json, sys
status = json.load(sys.stdin)["result"]["status"]
assert status["print_stats"]["state"] == "printing", status
print(status["virtual_sdcard"]["file_position"])'
}

during_a_print() {
    local start middle

    ask_klipper '{"id":1,"method":"gcode/script","params":{"script":"SDCARD_PRINT_FILE FILENAME=long.gcode"}}' >/dev/null
    sleep 3
    start=$(how_far_the_print_is)

    ! switch instead || fail "it did not ask"
    expect_back

    switch instead --yes
    expect_instead
    sleep 2
    middle=$(how_far_the_print_is)
    [ "$middle" -gt "$start" ] || fail "the print stands still"

    ! switch back || fail "it did not ask"
    expect_instead

    echo y | sh "$switch" back
    expect_back
    sleep 2
    [ "$(how_far_the_print_is)" -gt "$middle" ] || fail "the print stands still"
}

behind_a_sign_in() {
    mkdir "$TILLER_CONFIG"
    printf '[access]\nforce_logins = true\n' >"$TILLER_CONFIG/tiller.toml"

    switch beside
    curl --silent --fail --json '{"username": "maker", "password": "a pretend password"}' \
        "http://127.0.0.1:$TILLER_TRIAL_PORT/access/user" >/dev/null || fail "no user was made"

    switch instead
    says 401 "$(curl --silent --write-out '%{http_code}' "http://127.0.0.1:$TILLER_PORT/server/info")" ||
        fail "it does not ask for a sign-in, so this proves nothing"

    switch back
    expect_back
}

what_the_image_does() {
    local there

    switch instead

    says '<title>' "$(curl --silent --fail "http://127.0.0.1:$TILLER_PORT/")" || fail "no website is served"
    "$program" exec "$TILLER_CONTAINER" /usr/bin/tillerd --healthcheck || fail "it does not call itself well"

    curl --silent --fail --form root=gcodes --form "file=@$data/gcodes/parts/short.gcode;filename=sent.gcode" \
        "http://127.0.0.1:$TILLER_PORT/server/files/upload" >/dev/null || fail "an upload was refused"
    there=$(/usr/bin/stat --format %u:%g "$data/gcodes/sent.gcode" "$data/tiller.redb" | sort -u)
    [ "$there" = "$(/usr/bin/id -u):$(/usr/bin/id -g)" ] || fail "files belong to $there"

    says 'inside a .* container' "$(info_on "$TILLER_PORT")" || fail "server.info does not tell of the container"

    stop_klipper
    wait_until_klipper_is false
    start_klipper
    wait_until_klipper_is true

    rm "$data/gcodes/sent.gcode"
    switch back
    expect_back
}

the_test_picture() {
    local camera

    camera=$(curl --silent --fail --json '{"source": "test_picture"}' \
        "http://127.0.0.1:$TILLER_TRIAL_PORT/tiller/cameras/add") || fail "the test picture was not taken as a camera"
    camera=$(python3 -c 'import json, sys; print(json.loads(sys.argv[1])["result"]["camera"]["snapshot_url"])' "$camera")

    curl --silent --fail --retry 5 --retry-all-errors "http://127.0.0.1:$TILLER_TRIAL_PORT$camera" \
        >"$STAGE/picture.jpeg" || fail "no picture came"
    is_a_whole_picture "$STAGE/picture.jpeg" || fail "what came is no picture"
}

is_a_whole_picture() {
    python3 - "$1" <<'END'
import sys

with open(sys.argv[1], "rb") as file:
    picture = file.read()

print(f"a picture of {len(picture)} bytes")
is_whole = picture.startswith(b"\xff\xd8\xff") and picture.rstrip(b"\0").endswith(b"\xff\xd9")
sys.exit(not (is_whole and len(picture) > 10_000))
END
}

encoders() {
    curl --silent --fail --max-time 120 --json '{}' "http://127.0.0.1:$TILLER_TRIAL_PORT/tiller/cameras/options"
}

inside() {
    "$program" exec "$TILLER_CONTAINER" "$@"
}

a_picture_of_its_own() {
    local offered chip

    switch beside
    the_test_picture

    [ "$(inside stat --format '%d %i' /dev)" = "$(/usr/bin/stat --format '%d %i' /dev)" ] ||
        fail "a camera plugged in later would not be seen"
    ! inside ls /dev/pts | grep '[0-9]' || fail "the terminals of the computer are in the container"

    offered=$(encoders) || fail "nothing is told about encoders"
    echo "$offered"
    works_in x264 "$offered" || fail "no video can be made"

    for chip in $(compgen -G '/dev/dri/renderD*'); do
        says "\"$chip\"" "$offered" || fail "$chip is not in the container"
    done

    switch back
    expect_back
}

neither_cameras_nor_graphics_chips() {
    : >"$STAGE/no-groups"

    [ ! -d /dev/dri ] || keep_podman_from "${cameras_of_this_computer[@]}" /dev/dri

    switch instead
    expect_instead
    switch back
    expect_back

    switch beside
    expect_beside
    says 'no graphics device' "$(encoders)" || fail "there is a graphics chip, so this proves nothing"
    the_test_picture

    switch back
    expect_back
}

works_in() {
    python3 - "$1" "$2" <<'END'
import json
import sys

offers = json.loads(sys.argv[2])["result"]["encoders"]
sys.exit(not any(offer["encoder"] == sys.argv[1] and offer["works"] for offer in offers))
END
}

by_compose() {
    local user group
    user=$(/usr/bin/id -u)
    group=$(/usr/bin/id -g)

    TILLER_HOME=$STAGE/home TILLER_UID=$user TILLER_GID=$group \
        "$program" compose --file "$PRETENDERS/../compose.yaml" --project-name "$TILLER_CONTAINER" up --detach

    wait_until tillerd "$TILLER_TRIAL_PORT"
    expect_beside

    switch instead
    expect_instead
    switch back
    expect_back
}

wait_until_klipper_is() {
    for _ in $(seq 200); do
        [[ $(info_on "$TILLER_PORT") == *"\"klippy_connected\":$1"* ]] && return
        sleep 0.1
    done

    fail "tillerd does not see that Klipper being there is $1"
}

play() {
    furnish "$1"
    trap clear_away EXIT

    "$1"

    [ ! -s "$STAGE/unexpected" ] || fail "$(cat "$STAGE/unexpected")"
}

declare -A playing

leave_out() {
    local scenario=$1 why=$2

    echo "skipped $scenario: $why"
    mapfile -t scenarios < <(printf '%s\n' "${scenarios[@]}" | grep -vx "$scenario")
}

if [ -n "$rootless" ]; then
    leave_out by_compose "podman without root takes no rules for devices"
elif ! "$program" compose version >/dev/null 2>&1; then
    leave_out by_compose "$program has no compose here"
fi

if [ "$program" != podman ] && compgen -G '/dev/dri/renderD*' >/dev/null; then
    leave_out neither_cameras_nor_graphics_chips "only podman can keep the graphics chip of this computer out of it"
fi

for scenario in "${scenarios[@]}"; do
    (play "$scenario") >"$work/$scenario.log" 2>&1 &
    playing[$scenario]=$!
done

failed=0

for scenario in "${scenarios[@]}"; do
    if wait "${playing[$scenario]}"; then
        echo "ok      $scenario"
    else
        failed=1
        echo "FAILED  $scenario"
        sed 's/^/        /' "$work/$scenario.log"
    fi
done

if [ -n "${KEEP:-}" ]; then
    echo "kept in $work"
else
    rm -rf "$work"
fi

exit "$failed"
