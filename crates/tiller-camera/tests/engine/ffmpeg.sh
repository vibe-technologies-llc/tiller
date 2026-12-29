#!/bin/sh
here=$(dirname "$0")
echo "$*" >> "$here/calls"

case "$*" in
*-encoders*)
    cat "$here/encoders"
    exit 0
    ;;
*image2pipe*)
    if [ -e "$here/film_fails" ]; then
        cat "$here/film_fails" >&2
        exit 1
    fi

    for broken in $(cat "$here/film_broken" 2> /dev/null); do
        case "$*" in
        *"$broken"*)
            echo "[$broken @ 0x5] $broken gave up on the film" >&2
            exit 1
            ;;
        esac
    done

    for into in "$@"; do :; done

    if [ "$into" = pipe:1 ]; then
        cat
        exit 0
    fi

    if [ -e "$here/film_opens_late" ]; then
        folder=$(cat "$here/film_opens_late")
        (
            while :; do
                found=
                for part in "$folder"/.tiller-*.part; do
                    if [ -e "$part" ]; then
                        found=1
                    fi
                done
                [ -z "$found" ] && break
                sleep 0.01
            done
            printf 'late' > "$into"
            : > "$here/wrote_late"
        ) &
        echo $$ >> "$here/films"
        while [ -e "$here/film_lasts" ]; do
            sleep 0.02
        done
        cat > /dev/null
        exit 0
    fi

    echo $$ >> "$here/films"
    cat > "$into"

    while [ -e "$here/film_lasts" ]; do
        sleep 0.02
    done
    exit 0
    ;;
*-version*)
    echo "ffmpeg version 7.1-pretend Copyright"
    exit 0
    ;;
*-frames:v*)
    for broken in $(cat "$here/broken" 2> /dev/null); do
        case "$*" in
        *"$broken"*)
            echo "[$broken @ 0x5] Cannot open what $broken needs" >&2
            exit 1
            ;;
        esac
    done
    cat "$here/key"
    exit 0
    ;;
esac

previous=
pictures=
video=

for argument in "$@"; do
    case "$previous" in
    mpjpeg) pictures=/dev/fd/${argument#pipe:} ;;
    *skip_trailer) video=/dev/fd/${argument#pipe:} ;;
    esac
    previous=$argument
done

echo $$ >> "$here/started"

if [ -n "$pictures" ]; then
    exec 3> "$pictures"
fi

if [ -n "$video" ]; then
    exec 4> "$video"
    cat "$here/head" >&4
fi

number=0

while :; do
    number=$((number + 1))

    if [ -e "$here/crash" ]; then
        cat "$here/crash" >&2
        exit 1
    fi

    if [ ! -e "$here/stuck" ]; then
        if [ -n "$pictures" ]; then
            printf -- '--ffmpeg\r\nContent-type: image/jpeg\r\nContent-length: %d\r\n\r\n' 27 >&3
            cat "$here/picture" >&3
            printf '%06d\r\n' "$number" >&3
        fi

        if [ -n "$video" ]; then
            if [ $((number % 5)) -eq 1 ]; then
                cat "$here/key" >&4
            else
                cat "$here/change" >&4
            fi
        fi
    fi

    sleep 0.02
done
