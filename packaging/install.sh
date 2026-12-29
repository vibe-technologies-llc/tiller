#!/usr/bin/env bash
set -euo pipefail

usage='usage: install.sh server|desktop <root> <licence-directory>'
part=${1:?$usage}
root=${2:?$usage}
licences=$root${3:?$usage}

cd "$(dirname "${BASH_SOURCE[0]}")/.."

built=${CARGO_TARGET_DIR:-target}/release

case $part in
    server)
        install -Dm755 "$built/tillerd" "$root/usr/bin/tillerd"
        install -Dm644 packaging/tillerd@.service "$root/usr/lib/systemd/system/tillerd@.service"
        install -Dm644 packaging/sysusers.conf "$root/usr/lib/sysusers.d/tiller-server.conf"
        install -Dm644 packaging/tillerd.rules "$root/usr/share/polkit-1/rules.d/tillerd.rules"
        install -Dm644 packaging/tiller.toml "$root/etc/tiller/tiller.toml"
        install -d "$root/usr/share/tiller"

        for macro in klipper/*.cfg; do
            if [ -f "$macro" ]; then
                install -Dm644 "$macro" "$root/usr/share/tiller/$macro"
            fi
        done
        ;;
    desktop)
        install -Dm755 "$built/tiller" "$root/usr/bin/tiller"
        install -Dm644 packaging/tiller.desktop "$root/usr/share/applications/tiller.desktop"
        install -Dm644 packaging/tiller.svg "$root/usr/share/icons/hicolor/scalable/apps/tiller.svg"
        ;;
    *) echo "$usage" >&2; exit 2 ;;
esac

install -Dm644 LICENSE "$licences/LICENSE"

for font_licence in assets/fonts/*-LICENSE.txt; do
    install -Dm644 "$font_licence" "$licences/${font_licence##*/}"
done
