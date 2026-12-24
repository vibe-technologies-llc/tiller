#!/bin/sh
set -u

usage='usage: tiller-container.sh beside|instead|back|status [--yes]

  beside    try tillerd on port 7126, with Moonraker left alone
  instead   put tillerd in the place of Moonraker, on port 7125
  back      take tillerd away and give the printer back to Moonraker
  status    say who serves the printer now

  --yes     do not ask, not even during a print'

settings=TILLER_CONFIG,TILLER_CONTAINER,TILLER_DATA,TILLER_IMAGE,TILLER_PORT,TILLER_SOCKET,TILLER_TRIAL_PORT,TILLER_USER,MOONRAKER_SERVICE

configuration=${TILLER_CONFIG:-/etc/tiller}
container=${TILLER_CONTAINER:-tiller}
image=${TILLER_IMAGE:-tiller}
port=${TILLER_PORT:-7125}
trial_port=${TILLER_TRIAL_PORT:-7126}
service=${MOONRAKER_SERVICE:-moonraker}

every_camera='81:*'
first_graphics_chip=226:128
second_graphics_chip=226:129

patience_with_tillerd=60
patience_with_moonraker=90

program=
guard=
says_yes=

say() {
    printf '%s\n' "$*"
}

give_up() {
    say "$*" >&2
    exit 1
}

within() {
    timeout -k 5 "$@"
}

about_the_service() {
    systemctl show --property "$1" --value "$service.service" 2>/dev/null
}

find_the_printer() {
    user=${TILLER_USER:-$(about_the_service User)}
    home=
    [ -z "$user" ] || home=$(getent passwd "$user" | cut -d: -f6)

    environment=$(about_the_service EnvironmentFiles)
    environment=${environment%% (*}

    case $environment in
        */systemd/moonraker.env) data=${environment%/systemd/moonraker.env} ;;
        *) data=${home:+$home/printer_data} ;;
    esac

    data=${TILLER_DATA:-$data}
    in_place=$data/.tiller-in-place

    socket=${TILLER_SOCKET:-$data/comms/klippy.sock}
    [ -n "${TILLER_SOCKET:-}" ] || [ -S "$socket" ] || socket=/tmp/klippy_uds
}

refuse_without_a_printer() {
    [ -n "$home" ] ||
        give_up "Whose printer is this? Name the user Klipper runs as: TILLER_USER=pi"
    [ -d "$data" ] ||
        give_up "There is no folder $data. Name the one that holds config and gcodes: TILLER_DATA=/path"
    [ -S "$socket" ] ||
        give_up "Klipper's socket is not at $socket. Is Klipper running? Else name it: TILLER_SOCKET=/path"
}

find_the_image() {
    for program in docker podman; do
        if command -v "$program" >/dev/null && within 30 "$program" image inspect "$image" >/dev/null 2>&1; then
            return
        fi
    done

    give_up "Neither docker nor podman has an image named $image. Load it first: docker load --input <file>"
}

is_podman() {
    "$program" --version 2>/dev/null | grep -qi podman
}

rules_devices() {
    [ "$(within 30 "$program" info --format '{{.Host.Security.Rootless}}' 2>/dev/null)" != true ]
}

number_of_the_group() {
    getent group "$1" | cut -d: -f3
}

who_answers_on() {
    python3 - "$1" <<'END'
import json
import sys
import urllib.error
import urllib.request

opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

try:
    with opener.open(f"http://127.0.0.1:{sys.argv[1]}/server/info", timeout=5) as reply:
        info = json.load(reply)["result"]
except urllib.error.HTTPError as refused:
    print("somebody" if refused.code == 401 else "nobody")
except Exception:
    print("nobody")
else:
    is_ours = str(info.get("moonraker_version")).startswith("tiller-")
    name = "tillerd" if is_ours else "moonraker"
    print(name, "joined" if info.get("klippy_connected") else "alone")
END
}

file_being_printed() {
    python3 - "$socket" <<'END'
import json
import socket
import sys

question = {"id": 1, "method": "objects/query", "params": {"objects": {"print_stats": None}}}

try:
    with socket.socket(socket.AF_UNIX) as klipper:
        klipper.settimeout(5)
        klipper.connect(sys.argv[1])
        klipper.sendall(json.dumps(question).encode() + b"\x03")
        heard = b""

        while b"\x03" not in heard:
            more = klipper.recv(65536)

            if not more:
                break

            heard += more

    stats = json.loads(heard.split(b"\x03")[0])["result"]["status"]["print_stats"]

    if stats["state"] in ("printing", "paused"):
        print(stats["filename"] or "a file")
except Exception:
    pass
END
}

ask_during_a_print() {
    file=$(file_being_printed)

    [ -n "$file" ] || return 0

    say "$file is being printed. Klipper prints it by itself, so the print goes on," \
        "but the apps lose their connection for a moment."

    [ -z "$says_yes" ] || return 0

    printf 'Switch now? [y/N] '
    read -r answer || answer=

    case $answer in
        y | Y | yes) ;;
        *) give_up "Nothing was changed." ;;
    esac
}

container_is_there() {
    within 30 "$1" container inspect "$container" >/dev/null 2>&1
}

remove_the_container() {
    for each in docker podman; do
        if command -v "$each" >/dev/null && container_is_there "$each"; then
            say "Taking the container away."
            within 30 "$each" stop -t 10 "$container" >/dev/null 2>&1
            within 30 "$each" rm --force "$container" >/dev/null 2>&1
        fi
    done

    end_what_the_container_program_left_running
}

tillerds_of_ours() {
    grep -lsx tillerd /proc/[0-9]*/comm | while read -r found; do
        process=${found%/comm}

        if { tr '\0' '\n' <"$process/environ"; } 2>/dev/null | grep -qx "TILLER_CONTAINER=$container"; then
            say "${process#/proc/}"
        fi
    done
}

end_what_the_container_program_left_running() {
    for signal in TERM KILL; do
        left=$(tillerds_of_ours)

        [ -n "$left" ] || return 0

        say "The container program did not stop tillerd. Ending it directly."

        for process in $left; do
            kill -s "$signal" "$process" 2>/dev/null
        done

        sleep 5
    done
}

start_after_a_reboot() {
    unit=docker
    ! is_podman || unit=podman-restart

    if ! systemctl is-enabled --quiet "$unit.service"; then
        say "Enabling $unit.service, so that the container is there after a reboot."
        systemctl enable --quiet "$unit.service"
    fi
}

run_tillerd_on() {
    own_port=$1
    shift

    set -- run --detach --pull never --name "$container" --restart always "$@" \
        --network host --pid host --user "$(id -u "$user"):$(id -g "$user")" \
        --read-only --cap-drop all --security-opt no-new-privileges \
        --log-opt max-size=10m \
        --env "HOME=$home" --env "USER=$user" --env "TILLER_CONTAINER=$container" \
        --env "TILLER_DATA=$data" --env "TILLER_PORT=$own_port" --env "TILLER_SOCKET=$socket" \
        --volume "$data:$data" --volume /dev:/dev:ro

    if is_podman; then
        set -- "$@" --mount type=devpts,destination=/dev/pts
    else
        set -- "$@" --tmpfs /dev/pts
    fi

    if rules_devices; then
        for device in "$every_camera" "$first_graphics_chip" "$second_graphics_chip"; do
            set -- "$@" --device-cgroup-rule "c $device rw"
        done
    fi

    for group in video render; do
        number=$(number_of_the_group "$group")
        [ -z "$number" ] || set -- "$@" --group-add "$number"
    done

    case $socket in
        "$data"/*) ;;
        *) set -- "$@" --volume "${socket%/*}:${socket%/*}:ro" ;;
    esac

    for place in "$home/klipper" /etc/localtime /etc/os-release; do
        [ ! -e "$place" ] || set -- "$@" --volume "$place:$place:ro"
    done

    [ ! -d "$configuration" ] || set -- "$@" --volume "$configuration:/etc/tiller:ro"

    within 60 "$program" "$@" "$image" >/dev/null
}

is_joined_by_its_log() {
    within 30 "$program" logs "$container" 2>&1 |
        grep 'klipper .* state=' | tail -n 1 | grep -qv Disconnected
}

seconds_since_the_start() {
    read -r seconds _ </proc/uptime
    say "${seconds%%.*}"
}

wait_for_tillerd_on() {
    say "Waiting for tillerd to answer on port $1 and to join Klipper."
    until=$(($(seconds_since_the_start) + patience_with_tillerd))

    while [ "$(seconds_since_the_start)" -lt "$until" ]; do
        case $(who_answers_on "$1") in
            "tillerd joined") return 0 ;;
            somebody) ! is_joined_by_its_log || return 0 ;;
        esac

        sleep 1
    done

    say "It does not. The last it said:" >&2
    within 30 "$program" logs --tail 15 "$container" >&2
    return 1
}

wait_for_moonraker() {
    until=$(($(seconds_since_the_start) + $1))

    while [ "$(seconds_since_the_start)" -lt "$until" ]; do
        case $(who_answers_on "$port") in
            moonraker* | somebody) return 0 ;;
        esac

        sleep 1
    done

    return 1
}

go_back() {
    trap '' HUP INT TERM

    if ! systemctl is-enabled --quiet "$service.service"; then
        say "Having $service.service start with the computer again."
        systemctl enable --quiet "$service.service"
    fi

    rm -f "$in_place"

    remove_the_container

    if ! wait_for_moonraker 2; then
        say "Starting Moonraker."
        systemctl restart "$service.service"
    fi

    if wait_for_moonraker "$patience_with_moonraker"; then
        say "Moonraker answers on port $port. Everything is as it was."
        return 0
    fi

    say "Moonraker does not answer on port $port. tillerd is not in its way any more." \
        "See why: sudo journalctl --unit $service --lines 50" >&2
    return 1
}

go_back_if_this_is_cut_off() {
    script=$$

    (
        trap '' HUP INT PIPE

        while kill -0 "$script" 2>/dev/null; do
            sleep 1
        done

        go_back
    ) </dev/null >/dev/null 2>&1 &

    guard=$!
    trap 'say "Interrupted, so going back."; go_back; leave 1' HUP INT TERM
}

leave() {
    kill "$guard" 2>/dev/null
    exit "$1"
}

beside() {
    refuse_without_a_printer
    find_the_image

    if [ -e "$in_place" ]; then
        say "tillerd is in the place of Moonraker, so first back."
        ask_during_a_print
        go_back_if_this_is_cut_off
        go_back || leave 1
        kill "$guard" 2>/dev/null
        trap - HUP INT TERM
    fi

    if container_is_there "$program" && [ "$(who_answers_on "$trial_port")" = "tillerd joined" ]; then
        say "tillerd is there already, beside Moonraker: http://$(uname -n):$trial_port"
        return
    fi

    remove_the_container
    start_after_a_reboot

    say "Starting tillerd beside Moonraker."

    if ! run_tillerd_on "$trial_port" || ! wait_for_tillerd_on "$trial_port"; then
        remove_the_container
        give_up "tillerd was taken away again. Moonraker was not touched."
    fi

    say "tillerd answers beside Moonraker: http://$(uname -n):$trial_port"
}

instead() {
    refuse_without_a_printer
    find_the_image

    systemctl cat "$service.service" >/dev/null 2>&1 ||
        give_up "There is no $service.service to go back to, so tillerd does not take its place."

    if [ -e "$in_place" ] && [ "$(who_answers_on "$port")" = "tillerd joined" ] &&
        ! systemctl is-enabled --quiet "$service.service"; then
        say "tillerd is in the place of Moonraker already, on port $port."
        return
    fi

    ask_during_a_print
    says_yes=yes
    beside

    go_back_if_this_is_cut_off

    say "Stopping Moonraker."
    remove_the_container
    systemctl stop "$service.service"

    say "Starting tillerd in its place."

    if : >"$in_place" &&
        run_tillerd_on "$port" --mount "type=bind,source=$in_place,target=$in_place,readonly" &&
        wait_for_tillerd_on "$port" &&
        systemctl disable --quiet "$service.service"; then
        say "tillerd serves the printer on port $port, and does so after a reboot."
        say "Back to Moonraker, whenever you like: sudo sh $0 back"
        leave 0
    fi

    say "That did not work, so going back." >&2
    go_back
    leave 1
}

back() {
    ask_during_a_print
    go_back_if_this_is_cut_off
    go_back
    leave $?
}

in_words() {
    case $1 in
        "tillerd joined") say "tillerd, joined to Klipper" ;;
        "tillerd alone") say "tillerd, without Klipper" ;;
        "moonraker joined") say "Moonraker, joined to Klipper" ;;
        "moonraker alone") say "Moonraker, without Klipper" ;;
        somebody) say "somebody who asks for a sign-in" ;;
        *) say "nobody" ;;
    esac
}

status() {
    on_the_port=$(who_answers_on "$port")

    say "Port $port: $(in_words "$on_the_port")"
    say "Port $trial_port: $(in_words "$(who_answers_on "$trial_port")")"

    if systemctl is-enabled --quiet "$service.service"; then
        say "After a reboot: Moonraker"
        [ ! -e "$in_place" ] || say "This was left halfway. Run instead or back once more."
    elif [ -e "$in_place" ]; then
        say "After a reboot: tillerd"
    else
        say "After a reboot: nobody. Run back once more."
    fi

    [ "$on_the_port" != nobody ]
}

wish=
for argument in "$@"; do
    case $argument in
        beside | instead | back | status) wish=$argument ;;
        --yes) says_yes=yes ;;
        *) give_up "$usage" ;;
    esac
done

[ -n "$wish" ] || give_up "$usage"

if [ "$(id -u)" -ne 0 ]; then
    exec sudo --preserve-env="$settings" sh "$0" "$@"
fi

trap '' PIPE
find_the_printer
"$wish"
